mod catalog;
mod fetch;
mod provider;
mod providers;
mod store;

use anyhow::Result;
use provider::Ctx;
use std::sync::Arc;
use std::time::Instant;
use store::Store;

fn help() {
    println!(
        "bdterm: free/legal Bangladesh data ingestion\n\n\
         USAGE:\n  bdterm init                    create DB, seed source catalog\n  \
         bdterm catalog                 list sources and URLs\n  \
         bdterm run [source_id|all]     run providers\n  \
         bdterm health                  freshness / health report\n  \
         bdterm import-prices <csv>     import ticker,date,close,volume (your own DSE/CSE export)\n\n\
         ENV: FRED_API_KEY for FRED. Put RSS URLs in feeds.txt."
    );
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(String::as_str).unwrap_or("help");
    let store = Store::open("bdterm.db", "data/raw")?;

    match cmd {
        "init" => println!("database ready: {} sources seeded", catalog::CATALOG.len()),
        "catalog" => {
            for m in catalog::CATALOG {
                let v = if m.verified { "verified" } else { "UNVERIFIED" };
                println!("{:<16} [{:<10}] {:<10} {}\n    {}\n    licence: {}", m.id, m.domain, v, m.name, m.url, m.license);
            }
        }
        "health" => {
            for line in store.health_report()? {
                println!("{line}");
            }
        }
        "import-prices" => {
            let path = args.get(2).map(String::as_str).unwrap_or_else(|| {
                eprintln!("usage: bdterm import-prices <file.csv>");
                std::process::exit(2)
            });
            let text = std::fs::read_to_string(path)?;
            let raw_id = store.save_raw("user_import", path, Some("text/csv"), text.as_bytes())?;
            let recs = providers::misc::parse_price_csv(&text, "dse");
            let n = store.insert_records("user_import", Some(raw_id), &recs)?;
            println!("imported {n} rows");
        }
        "run" => {
            let target = args.get(2).map(String::as_str).unwrap_or("all");
            let ctx = Ctx { fetcher: Arc::new(fetch::Fetcher::new(store.clone())?), store: store.clone() };
            for p in providers::registry() {
                if target != "all" && target != p.id() {
                    continue;
                }
                let t = Instant::now();
                match p.fetch(&ctx).await {
                    Ok(out) => match store.insert_records(p.id(), out.raw_id, &out.records) {
                        Ok(n) => {
                            store.record_health(p.id(), true, n, t.elapsed().as_millis(), None);
                            println!("● {:<16} {n} rows", p.id());
                        }
                        Err(e) => {
                            store.record_health(p.id(), false, 0, t.elapsed().as_millis(), Some(&e.to_string()));
                            println!("✗ {:<16} store error: {e}", p.id());
                        }
                    },
                    Err(e) => {
                        store.record_health(p.id(), false, 0, t.elapsed().as_millis(), Some(&e.to_string()));
                        println!("✗ {:<16} {e}", p.id());
                    }
                }
            }
        }
        _ => help(),
    }
    Ok(())
}
