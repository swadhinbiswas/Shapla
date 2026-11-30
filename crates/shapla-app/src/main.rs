//! Shapla Terminal — entry point.
//!
//! The Elm Architecture: a single `AppState` mutated by key/message handlers,
//! rendered purely by `view::render`. Network work lives in a tokio worker.

use std::{path::PathBuf, time::Duration};

use shapla_app::{model, once, update, view};

use anyhow::Result;
use clap::Parser;
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use serde::Deserialize;
use shapla_core::{format::NumberMode, Note};
#[cfg(feature = "open")]
use shapla_data::open::OpenDataProvider;
use shapla_data::{
    cache::Cache, empty::empty_snapshot, mock::default_notes, provider::DataProvider,
};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
use tracing_subscriber::prelude::*;

use model::AppState;
use update::{apply_data, handle_key, Msg};

#[cfg(feature = "ai")]
use shapla_data::ai;
#[cfg(feature = "bb-live")]
use shapla_data::bb::BbProvider;
#[cfg(all(
    feature = "dse-live",
    feature = "bb-live",
    feature = "rss",
    feature = "worldbank"
))]
use shapla_data::combined::CombinedProvider;
#[cfg(feature = "dse-live")]
use shapla_data::dse::DseJsonProvider;
#[cfg(feature = "licensed")]
use shapla_data::licensed::LicensedProvider;
#[cfg(feature = "live")]
use shapla_data::live::LiveProvider;
#[cfg(feature = "rss")]
use shapla_data::rss::RssProvider;

#[derive(Parser, Debug)]
#[command(
    name = "shapla",
    version = "0.1.0",
    about = "Bangladesh Intelligence Terminal"
)]
struct Cli {
    /// Use only the cached snapshot; no network requests.
    #[arg(long)]
    offline: bool,
    /// Enable live providers where a stable public API exists.
    #[arg(long)]
    live: bool,
    /// Opt in to DSE's live JSON API (requires the dse-live feature and permission).
    #[arg(long, conflicts_with = "bb_live")]
    dse_live: bool,
    /// Opt in to Bangladesh Bank's FX table (requires the bb-live feature).
    #[arg(long, conflicts_with = "dse_live")]
    bb_live: bool,
    /// Enable AI news summaries (requires the ai feature and OPENAI_API_KEY).
    #[arg(long)]
    ai: bool,
    /// Fetch live RSS headlines (requires the rss feature; opt-in).
    #[arg(long, conflicts_with_all = ["dse_live", "bb_live", "live"])]
    rss: bool,
    /// Path to a TOML config file.
    #[arg(long)]
    config: Option<PathBuf>,
    /// Disable animations and transient effects (--no-anim alias).
    #[arg(long, alias = "no-anim")]
    no_animation: bool,
    /// Use a licensed feed (requires --config with [licensed] url).
    #[arg(long)]
    licensed: bool,
    /// Directory for cache, notes and logs.
    #[arg(long)]
    data_dir: Option<PathBuf>,
    /// Run one research action without the TUI: paper, report, dataset or all.
    #[arg(long, value_name = "ACTION")]
    once: Option<String>,
    /// Import a portfolio CSV at startup (symbol,quantity,avg_cost).
    #[arg(long)]
    import: Option<PathBuf>,
}

#[derive(Clone, Debug, Deserialize)]
struct FeedConfig {
    name: String,
    url: String,
}

#[derive(Debug, Deserialize, Default)]
struct Config {
    theme: Option<String>,
    number_mode: Option<String>,
    refresh_secs: Option<u64>,
    /// Optional RSS feeds; replaces the built-in list.
    rss_feeds: Option<Vec<FeedConfig>>,
    /// Optional World Bank endpoints; replaces the built-in URLs.
    worldbank_gdp_url: Option<String>,
    worldbank_cpi_url: Option<String>,
    licensed_url: Option<String>,
    licensed_key_env: Option<String>,
}

impl Config {
    fn feeds(&self) -> Vec<(String, String)> {
        self.rss_feeds
            .as_ref()
            .map(|feeds| {
                feeds
                    .iter()
                    .map(|f| (f.name.clone(), f.url.clone()))
                    .collect()
            })
            .unwrap_or_default()
    }
}

fn main() -> Result<()> {
    let _ = color_eyre::install();
    let cli = Cli::parse();
    let data_dir = cli.data_dir.clone().unwrap_or_else(|| {
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("shapla")
    });
    std::fs::create_dir_all(&data_dir)?;

    init_logging(&data_dir)?;
    let config = load_config(&cli);
    let cache_path = data_dir.join("shapla.sqlite");
    let cache = Cache::open(&cache_path)?;

    let initial = cache.load().ok().flatten().unwrap_or_else(empty_snapshot);
    let mut notes = default_notes();
    for (key, body) in cache.load_notes().unwrap_or_default() {
        notes.retain(|n| n.key != key);
        notes.push(Note { key, body });
    }

    let use_dse = cli.dse_live;
    let use_bb = cli.bb_live;
    let mut state = AppState::new(initial.clone(), notes, cli.live, use_dse, use_bb, cli.ai);
    state.data_dir = data_dir.clone();
    if let Ok(Some(filters)) = cache.load_setting::<model::ScreenerFilters>("screener") {
        state.screener = filters;
    }
    if let Ok(Some(watchlist)) = cache.load_setting::<Vec<String>>("watchlist") {
        state.watchlist = watchlist;
    }
    if let Ok(saved) = cache.load_holdings() {
        if !saved.is_empty() {
            let mut priced = saved;
            for h in &mut priced {
                if let Some(q) = state.data.instruments.iter().find(|q| q.symbol == h.symbol) {
                    h.market_price = q.price;
                }
            }
            state.data.holdings = priced;
        }
    }
    if let Ok(saved) = cache.load_alerts() {
        if !saved.is_empty() {
            state.alerts = saved;
        }
    }
    if use_dse {
        state.open_data = false;
        state.provider_name = "dse://live-json (opt-in)".into();
        state.notify("DSE live JSON enabled — verify permission and delayed status");
    } else if use_bb {
        state.open_data = false;
        state.provider_name = "bb://fx-table (opt-in)".into();
        state.notify("BB FX enabled — other domains remain mocked");
    }
    state.number_mode = match config.number_mode.as_deref() {
        Some("international") | Some("millions") => NumberMode::International,
        _ => NumberMode::Indian,
    };
    if let Some(theme) = config.theme.as_deref() {
        state.themes.by_name(theme);
    }
    if let Some(action) = &cli.once {
        let mut fresh = state;
        if cli.dse_live {
            #[cfg(feature = "dse-live")]
            {
                use shapla_data::provider::DataProvider;
                let rt = tokio::runtime::Runtime::new()?;
                if let Ok(snapshot) =
                    rt.block_on(shapla_data::dse::DseJsonProvider::new().snapshot())
                {
                    fresh.data = snapshot;
                }
            }
        }
        match once::run(action, &fresh) {
            Ok(message) => {
                println!("{}", message);
                return Ok(());
            }
            Err(error) => {
                eprintln!("{}", error);
                std::process::exit(1);
            }
        }
    }

    if let Some(path) = &cli.import {
        match update::load_portfolio_from_csv(&mut state.data, path) {
            Ok((imported, skipped)) => {
                update::persist_workspace(&state, &cache);
                state.notify(format!(
                    "Portfolio imported: {} rows ({} skipped)",
                    imported, skipped
                ));
            }
            Err(e) => {
                tracing::warn!("CSV import failed: {}", e);
                state.notify(format!("CSV import failed: {}", e));
            }
        }
    }

    // Channels: worker -> UI and UI -> worker.
    let (ui_tx, ui_rx) = unbounded_channel::<Msg>();
    let (worker_tx, worker_rx) = unbounded_channel::<Msg>();
    let refresh_secs = config.refresh_secs.unwrap_or(30);
    let worker_cache = cache_path.clone();
    let use_live = cli.live;
    let use_rss = cli.rss;
    #[cfg(feature = "licensed")]
    if cli.licensed {
        state.provider_name = "licensed://feed (operator supplied)".into();
        state.notify("Licensed feed enabled — verify config [licensed] url");
    }
    #[cfg(all(
        feature = "dse-live",
        feature = "bb-live",
        feature = "rss",
        feature = "worldbank"
    ))]
    if !cli.licensed && !use_dse && !use_bb && !use_live && !use_rss {
        state.provider_name = "real://dse+bb+rss+worldbank".into();
        state.real_prices = true;
        state.notify("Real feeds: DSE prices + BB rates + RSS + World Bank (delayed/unofficial)");
    }
    let licensed_url = config.licensed_url.clone();
    let licensed_key_env = config.licensed_key_env.clone();
    let configured_feeds = config.feeds();
    let wb_gdp_url = config.worldbank_gdp_url.clone();
    let wb_cpi_url = config.worldbank_cpi_url.clone();
    if use_rss {
        state.open_data = false;
        state.provider_name = "rss://headlines (opt-in)".into();
        state.notify("RSS headlines enabled — headlines only, opt-in");
    }

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    if cli.offline {
        state.provider_name = "cache only (offline)".into();
        state.open_data = false;
        drop(ui_tx);
        drop(worker_rx);
    } else {
        let _worker = runtime.spawn(async move {
            #[cfg(feature = "rss")]
            if use_rss {
                run_worker(
                    RssProvider::new(),
                    ui_tx,
                    worker_rx,
                    worker_cache,
                    refresh_secs.max(10),
                    true,
                )
                .await;
                return;
            }
            #[cfg(not(feature = "rss"))]
            let _ = use_rss;
            #[cfg(feature = "dse-live")]
            if use_dse {
                run_worker(
                    DseJsonProvider::new(),
                    ui_tx,
                    worker_rx,
                    worker_cache,
                    refresh_secs,
                    true,
                )
                .await;
                return;
            }
            #[cfg(not(feature = "dse-live"))]
            let _ = use_dse;
            #[cfg(feature = "bb-live")]
            if use_bb {
                run_worker(
                    BbProvider::new(),
                    ui_tx,
                    worker_rx,
                    worker_cache,
                    refresh_secs,
                    true,
                )
                .await;
                return;
            }
            #[cfg(not(feature = "bb-live"))]
            let _ = use_bb;
            #[cfg(feature = "live")]
            if use_live {
                run_worker(
                    LiveProvider::new(),
                    ui_tx,
                    worker_rx,
                    worker_cache,
                    refresh_secs,
                    true,
                )
                .await;
                return;
            }
            #[cfg(not(feature = "live"))]
            let _ = use_live;
            #[cfg(feature = "licensed")]
            if cli.licensed {
                if let Some(url) = licensed_url.clone() {
                    let key = licensed_key_env
                        .as_deref()
                        .and_then(|name| std::env::var(name).ok());
                    run_worker(
                        LicensedProvider::new(url, key),
                        ui_tx,
                        worker_rx,
                        worker_cache,
                        refresh_secs,
                        false,
                    )
                    .await;
                    return;
                }
                let _ = ui_tx.send(Msg::ProviderError(
                    "--licensed needs licensed_url in config.toml".into(),
                ));
            }
            #[cfg(not(feature = "licensed"))]
            let _ = (cli.licensed, licensed_url.clone(), licensed_key_env.clone());
            #[cfg(all(
                feature = "dse-live",
                feature = "bb-live",
                feature = "rss",
                feature = "worldbank"
            ))]
            if configured_feeds.is_empty() && wb_gdp_url.is_none() && wb_cpi_url.is_none() {
                run_worker(
                    CombinedProvider::new(),
                    ui_tx,
                    worker_rx,
                    worker_cache,
                    refresh_secs,
                    true,
                )
                .await;
                return;
            }
            #[cfg(feature = "open")]
            let provider =
                if configured_feeds.is_empty() && wb_gdp_url.is_none() && wb_cpi_url.is_none() {
                    OpenDataProvider::new()
                } else {
                    OpenDataProvider::with_sources(
                        configured_feeds,
                        wb_gdp_url.unwrap_or_else(|| shapla_data::worldbank::GDP_URL.to_string()),
                        wb_cpi_url.unwrap_or_else(|| shapla_data::worldbank::CPI_URL.to_string()),
                    )
                };
            #[cfg(feature = "open")]
            run_worker(provider, ui_tx, worker_rx, worker_cache, refresh_secs, true).await;
            #[cfg(not(feature = "open"))]
            {
                let _ = (ui_tx, worker_rx, worker_cache, refresh_secs);
            }
        });
    }

    // Terminal setup.
    enable_raw_mode()?;
    let mut stdout = std::io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    let result = run_ui(
        &mut terminal,
        &mut state,
        ui_rx,
        &worker_tx,
        &cache,
        cli.no_animation,
    );

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        DisableMouseCapture,
        LeaveAlternateScreen
    )?;
    terminal.show_cursor()?;
    result
}

async fn run_worker<P: DataProvider + Send + Sync + 'static>(
    provider: P,
    ui_tx: UnboundedSender<Msg>,
    mut worker_rx: UnboundedReceiver<Msg>,
    cache_path: PathBuf,
    refresh_secs: u64,
    respect_crawl_delay: bool,
) {
    // Public feeds get a 10s floor (TBS asks for >=10s); licensed feeds may poll faster.
    let floor = if respect_crawl_delay { 10 } else { 1 };
    let mut interval = tokio::time::interval(Duration::from_secs(refresh_secs.max(floor)));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut tick = 0u64;
    loop {
        let request = tokio::select! {
            msg = worker_rx.recv() => msg,
            _ = interval.tick() => Some(Msg::Refresh),
        };
        match request {
            None => break,
            Some(Msg::AiRequest) => {
                #[cfg(feature = "ai")]
                {
                    let headlines = Cache::open(&cache_path)
                        .ok()
                        .and_then(|c| c.load().ok().flatten())
                        .map(|d| {
                            d.news
                                .iter()
                                .map(|n| n.headline.clone())
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();
                    let summary = match ai::summarize(&headlines).await {
                        Ok(text) => text,
                        Err(e) => format!("AI error: {}", e),
                    };
                    let _ = ui_tx.send(Msg::AiSummary(summary));
                }
                #[cfg(not(feature = "ai"))]
                let _ = &ui_tx;
                continue;
            }
            Some(_) => {}
        }
        // Fetch first, then touch SQLite: rusqlite's Connection is `Send` but
        // not `Sync`, so it must not be held across an `.await` point.
        match provider.snapshot().await {
            Ok(mut data) => {
                tick += 1;
                data.tick = tick;
                if let Ok(cache) = Cache::open(&cache_path) {
                    let _ = cache.save(&data);
                }
                if ui_tx.send(Msg::Data(Box::new(data))).is_err() {
                    break;
                }
            }
            Err(e) => {
                tracing::warn!("provider error: {}", e);
                if ui_tx.send(Msg::ProviderError(e.to_string())).is_err() {
                    break;
                }
            }
        }
    }
}

fn anim_allowed() -> bool {
    if std::env::var("NO_COLOR").is_ok() {
        return false;
    }
    if std::env::var("SHAPLA_NO_ANIM").is_ok() {
        return false;
    }
    let term = std::env::var("TERM").unwrap_or_default();
    !(term.is_empty() || term == "dumb" || term == "vt100")
}

fn run_ui(
    terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
    state: &mut AppState,
    mut ui_rx: UnboundedReceiver<Msg>,
    worker_tx: &UnboundedSender<Msg>,
    cache: &Cache,
    no_animation: bool,
) -> Result<()> {
    state.anim_enabled = !no_animation && anim_allowed();
    let mut last_render = std::time::Instant::now();
    while !state.quit {
        if event::poll(Duration::from_millis(33))? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    handle_key(state, key, worker_tx, cache)?;
                }
                Event::Mouse(mouse) => update::handle_mouse(state, mouse),
                _ => {}
            }
        }
        while let Ok(msg) = ui_rx.try_recv() {
            match msg {
                Msg::Data(data) => apply_data(state, *data, cache),
                Msg::Refresh | Msg::AiRequest => {}
                Msg::ProviderError(text) => {
                    state.notify(format!("Feed error: {}", text));
                    state.dirty = true;
                }
                Msg::AiSummary(text) => {
                    state.ai_busy = false;
                    state.data.ai_summary = Some(text);
                    let _ = cache.save(&state.data);
                    state.notify("AI summary updated (AI-generated)");
                    state.dirty = true;
                }
            }
        }
        if let Some((_, at)) = &state.toast {
            if at.elapsed().as_secs() >= 4 {
                state.toast = None;
                state.dirty = true;
            }
        }
        let clock_tick = last_render.elapsed().as_secs() >= 1;
        // Animation cadence: ~20 FPS when enabled, otherwise only on change.
        let anim_tick = state.anim_enabled && last_render.elapsed().as_millis() >= 50;
        if state.dirty || clock_tick || anim_tick {
            terminal.draw(|f| view::render(f, state))?;
            state.dirty = false;
            last_render = std::time::Instant::now();
        }
    }
    Ok(())
}

fn init_logging(data_dir: &std::path::Path) -> Result<()> {
    let file_appender = tracing_appender::rolling::daily(data_dir, "shapla.log");
    let subscriber = tracing_subscriber::registry()
        .with(
            tracing_subscriber::fmt::layer()
                .with_writer(file_appender)
                .with_ansi(false),
        )
        .with(tracing_subscriber::filter::LevelFilter::INFO);
    tracing::subscriber::set_global_default(subscriber)?;
    Ok(())
}

fn load_config(cli: &Cli) -> Config {
    let path = cli.config.clone().unwrap_or_else(|| {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("shapla/config.toml")
    });
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| toml::from_str(&s).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod cli_tests {
    use super::*;

    #[test]
    fn default_cli_has_no_demo_flag() {
        let cli = Cli::try_parse_from(["shapla"]).unwrap();
        assert!(!cli.offline);
        assert!(!cli.dse_live);
    }

    #[test]
    fn offline_flag_is_accepted() {
        let cli = Cli::try_parse_from(["shapla", "--offline", "--data-dir", "/tmp/x"]).unwrap();
        assert!(cli.offline);
        assert_eq!(cli.data_dir.unwrap(), PathBuf::from("/tmp/x"));
    }

    #[test]
    fn live_provider_flags_conflict() {
        assert!(Cli::try_parse_from(["shapla", "--rss", "--live"]).is_err());
        assert!(Cli::try_parse_from(["shapla", "--dse-live", "--bb-live"]).is_err());
        assert!(Cli::try_parse_from(["shapla", "--not-a-flag"]).is_err());
    }
}
