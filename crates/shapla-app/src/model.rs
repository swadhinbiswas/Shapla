//! Complete application state. The view is a pure function of this struct.

use std::{cell::RefCell, path::PathBuf, time::Instant};

use shapla_core::format::NumberMode;
use shapla_core::{Alert, DataSet, GeoLayer, Note};
use shapla_geo::GeoLevel;
use shapla_ui::ThemeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    CommandCenter,
    Markets,
    Stock,
    Screener,
    FixedIncomeFx,
    Macro,
    Geo,
    News,
    Portfolio,
    CalendarBrief,
    Analysis,
    Quant,
    Research,
    Sources,
    Help,
}

impl Page {
    pub fn from_key(c: char) -> Option<Self> {
        Some(match c {
            '1' => Page::CommandCenter,
            '2' => Page::Markets,
            '3' => Page::Stock,
            '4' => Page::Screener,
            '5' => Page::FixedIncomeFx,
            '6' => Page::Macro,
            '7' => Page::Geo,
            '8' => Page::News,
            '9' => Page::Portfolio,
            '0' => Page::CalendarBrief,
            'Q' => Page::Quant,
            'R' => Page::Research,
            'A' => Page::Analysis,
            'S' => Page::Sources,
            '?' => Page::Help,
            _ => return None,
        })
    }

    pub fn title(self) -> &'static str {
        match self {
            Page::CommandCenter => "Command Center",
            Page::Markets => "Markets",
            Page::Stock => "Stock",
            Page::Screener => "Screener",
            Page::FixedIncomeFx => "Fixed Income & FX",
            Page::Macro => "Macro",
            Page::Geo => "GEO",
            Page::News => "News & Filings",
            Page::Portfolio => "Portfolio",
            Page::CalendarBrief => "Calendar & Brief",
            Page::Analysis => "Signal Analysis",
            Page::Quant => "Quant Workbench",
            Page::Research => "BD Quant Research",
            Page::Sources => "Sources & Health",
            Page::Help => "Help",
        }
    }

    pub fn panel_count(self) -> usize {
        match self {
            Page::CommandCenter => 6,
            Page::Markets => 5,
            Page::Stock => 4,
            Page::Screener => 2,
            Page::FixedIncomeFx => 5,
            Page::Macro => 4,
            Page::Geo => 2,
            Page::News => 5,
            Page::Portfolio => 4,
            Page::CalendarBrief => 3,
            Page::Analysis => 5,
            Page::Quant => 5,
            Page::Research => 5,
            Page::Sources => 2,
            Page::Help => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timeframe {
    D1,
    D5,
    M1,
    M6,
    Y1,
    Y5,
}

impl Timeframe {
    pub const ALL: [Timeframe; 6] = [
        Timeframe::D1,
        Timeframe::D5,
        Timeframe::M1,
        Timeframe::M6,
        Timeframe::Y1,
        Timeframe::Y5,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Timeframe::D1 => "1D",
            Timeframe::D5 => "5D",
            Timeframe::M1 => "1M",
            Timeframe::M6 => "6M",
            Timeframe::Y1 => "1Y",
            Timeframe::Y5 => "5Y",
        }
    }
    pub fn candle_count(self) -> usize {
        match self {
            Timeframe::D1 => 42,
            Timeframe::D5 => 70,
            Timeframe::M1 => 100,
            Timeframe::M6 => 140,
            Timeframe::Y1 => 170,
            Timeframe::Y5 => 180,
        }
    }

    /// Number of points to show on a plain line series (indices, FX).
    pub fn index_points(self, zoom: usize) -> usize {
        let base = match self {
            Timeframe::D1 => 24,
            Timeframe::D5 => 40,
            Timeframe::M1 => 60,
            Timeframe::M6 => 80,
            Timeframe::Y1 => 100,
            Timeframe::Y5 => 180,
        };
        (base / (zoom + 1)).max(8)
    }
    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|t| *t == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
    pub fn prev(self) -> Self {
        let i = Self::ALL.iter().position(|t| *t == self).unwrap_or(0);
        Self::ALL[(i + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StressScenario {
    None,
    TBillShock,
    BdtDepreciation,
    BankLiquidityCrunch,
}

impl StressScenario {
    pub fn label(self) -> &'static str {
        match self {
            StressScenario::None => "BASE",
            StressScenario::TBillShock => "+100bps T-BILL",
            StressScenario::BdtDepreciation => "-5% BDT",
            StressScenario::BankLiquidityCrunch => "BANK LIQUIDITY",
        }
    }

    /// Explicit, auditable scenario assumptions — not a forecast.
    pub fn sector_factor(self, sector: &str) -> f64 {
        let bank = sector == "Bank" || sector == "Finance";
        match self {
            StressScenario::None => 1.0,
            StressScenario::TBillShock => {
                if bank {
                    0.90
                } else {
                    0.96
                }
            }
            StressScenario::BdtDepreciation => {
                if sector == "Textile" || sector == "Food" {
                    1.02
                } else if bank {
                    0.94
                } else {
                    0.97
                }
            }
            StressScenario::BankLiquidityCrunch => {
                if bank {
                    0.85
                } else {
                    0.95
                }
            }
        }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ScreenerFilters {
    pub sector: String,
    pub category: String,
    pub min_pe: f64,
    pub max_pe: f64,
    pub min_yield: f64,
    pub sort_col: usize,
    pub sort_asc: bool,
}

impl Default for ScreenerFilters {
    fn default() -> Self {
        Self {
            sector: "All".into(),
            category: "All".into(),
            min_pe: 0.0,
            max_pe: 100.0,
            min_yield: 0.0,
            sort_col: 1,
            sort_asc: false,
        }
    }
}

pub struct AppState {
    pub page: Page,
    pub data: DataSet,
    pub themes: ThemeSet,
    pub number_mode: NumberMode,
    pub selected_stock: String,
    pub timeframe: Timeframe,
    pub chart_type: usize,
    pub show_indicators: [bool; 5],
    pub focus_panel: usize,
    pub instrument_index: usize,
    pub mover_index: usize,
    pub news_index: usize,
    pub calendar_index: usize,
    pub portfolio_index: usize,
    pub alert_index: usize,
    pub stress: StressScenario,
    pub geo_index: usize,
    pub geo_division_index: usize,
    pub geo_upazila_index: usize,
    pub geo_level: GeoLevel,
    pub geo_layer: GeoLayer,
    pub geo_layer_on: [bool; 9],
    pub command_open: bool,
    pub command_input: String,
    pub search_open: bool,
    pub search_input: String,
    pub note_open: bool,
    pub note_key: String,
    pub note_text: String,
    pub notes: Vec<Note>,
    pub alerts: Vec<Alert>,
    pub screener: ScreenerFilters,
    pub watchlist: Vec<String>,
    pub toast: Option<(String, Instant)>,
    pub dirty: bool,
    pub quit: bool,
    pub live: bool,
    /// True when equity prices came from a real exchange feed.
    pub real_prices: bool,
    /// True when the default open-data provider is active.
    pub open_data: bool,
    /// True when FX rates came from Bangladesh Bank.
    pub live_fx: bool,
    /// True when opt-in AI summaries are enabled.
    pub ai_enabled: bool,
    /// True while a summary request is in flight.
    pub ai_busy: bool,
    /// Directory for exports and local files.
    pub data_dir: PathBuf,
    /// Panel rectangles recorded by the renderer for mouse hit-testing.
    pub panel_areas: RefCell<Vec<(usize, ratatui::layout::Rect)>>,
    /// Optional comparison modal (two tickers).
    pub compare: Option<(String, String)>,
    /// Optional calculator popup text.
    pub calc_text: Option<String>,
    pub zoom: usize,
    pub crosshair: Option<usize>,
    pub last_refresh: Instant,
    /// Animation clock; reset on toggle of animation.
    pub anim_clock: Instant,
    /// Whether continuous animation is enabled.
    pub anim_enabled: bool,
    pub provider_name: String,
}

impl AppState {
    /// A fully populated demo state; the production binary and UI tests share it.
    pub fn new(
        data: DataSet,
        notes: Vec<Note>,
        live: bool,
        real_prices: bool,
        live_fx: bool,
        ai_enabled: bool,
    ) -> Self {
        Self {
            page: Page::CommandCenter,
            data,
            themes: shapla_ui::ThemeSet::new(),
            number_mode: NumberMode::Indian,
            selected_stock: "GP".into(),
            timeframe: Timeframe::D1,
            chart_type: 0,
            show_indicators: [false; 5],
            focus_panel: 0,
            instrument_index: 0,
            mover_index: 0,
            news_index: 0,
            calendar_index: 0,
            portfolio_index: 0,
            alert_index: 0,
            stress: StressScenario::None,
            geo_index: 0,
            geo_division_index: 0,
            geo_upazila_index: 0,
            geo_level: GeoLevel::Division,
            geo_layer: GeoLayer::Remittance,
            geo_layer_on: [true, true, false, false, false, false, false, false, false],
            command_open: false,
            command_input: String::new(),
            search_open: false,
            search_input: String::new(),
            note_open: false,
            note_key: "GP".into(),
            note_text: String::new(),
            notes,
            alerts: vec![
                Alert {
                    label: "DSEX above 6,000".into(),
                    condition: "index:DSEX > 6000".into(),
                    enabled: true,
                    triggered: false,
                },
                Alert {
                    label: "USD/BDT above 130".into(),
                    condition: "rate:USD/BDT > 130".into(),
                    enabled: true,
                    triggered: false,
                },
                Alert {
                    label: "Any circuit breaker hit".into(),
                    condition: "circuit:any".into(),
                    enabled: false,
                    triggered: false,
                },
            ],
            screener: ScreenerFilters::default(),
            watchlist: vec!["GP".into(), "BRACBANK".into()],
            toast: None,
            dirty: true,
            quit: false,
            live,
            real_prices,
            live_fx,
            open_data: true,
            ai_enabled,
            ai_busy: false,
            data_dir: PathBuf::from("."),
            panel_areas: RefCell::new(Vec::new()),
            compare: None,
            calc_text: None,
            zoom: 0,
            crosshair: None,
            last_refresh: std::time::Instant::now(),
            anim_clock: std::time::Instant::now(),
            anim_enabled: true,
            provider_name: "open://rss+worldbank (real data)".into(),
        }
    }

    pub fn current_theme(&self) -> &shapla_ui::Theme {
        self.themes.current()
    }

    pub fn notify(&mut self, message: impl Into<String>) {
        self.toast = Some((message.into(), Instant::now()));
        self.dirty = true;
    }

    pub fn focused(&self, panel: usize) -> bool {
        self.focus_panel == panel
    }

    pub fn anim_phase(&self) -> f64 {
        if !self.anim_enabled {
            return 0.0;
        }
        (self.anim_clock.elapsed().as_secs_f64() * std::f64::consts::TAU / 1.5).sin()
    }

    pub fn toggle_layer(&mut self, index: usize) {
        if index < self.geo_layer_on.len() {
            self.geo_layer_on[index] = !self.geo_layer_on[index];
            if self.geo_layer_on[index] {
                self.geo_layer = GeoLayer::ALL[index];
            }
            self.dirty = true;
        }
    }

    pub fn visible_layers(&self) -> Vec<GeoLayer> {
        GeoLayer::ALL
            .iter()
            .enumerate()
            .filter(|(i, _)| self.geo_layer_on[*i])
            .map(|(_, l)| *l)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeframes_change_series_length() {
        let short = Timeframe::D1.index_points(0);
        let long = Timeframe::Y5.index_points(0);
        assert!(short < long);
        assert!(Timeframe::D1.index_points(3) < short);
        assert!(Timeframe::D1.index_points(20) >= 8);
    }
}
