//! Main application state and event loop

use std::sync::Arc;
use std::time::{Duration, Instant};
use anyhow::Result;
use crossterm::event::{self, Event, KeyEvent, KeyCode, KeyModifiers};
use ratatui::{
    backend::CrosstermBackend,
    Terminal,
};
use tokio::sync::mpsc;
use tracing::{debug, info, warn};

use crate::theme::Theme;
use crate::keymap::{KeyBindings, Action, format_key_event, default_help_text};
use crate::components::{Component, Focusable, ComponentId};
use crate::screens::{Screen, ScreenId, ScreenManager};
use crate::widgets::*;

use installer_core::{
    config::*,
    install::*,
    step::*,
    rollback::*,
    i18n::*,
    logging::*,
};

/// Main application
pub struct InstallerApp {
    terminal: Terminal<CrosstermBackend<std::io::Stdout>>,
    theme: Theme,
    keymap: KeyBindings,
    i18n: LocalizationManager,
    screen_manager: ScreenManager,
    running: bool,
    suspended: bool,
    
    // Installation state
    installer: Option<Installer>,
    install_handle: Option<tokio::task::JoinHandle<Result<InstallResult>>>,
    progress_rx: Option<mpsc::Receiver<ProgressInfo>>,
    current_progress: ProgressInfo,
    installation_complete: bool,
    install_result: Option<InstallResult>,
    
    // UI state
    show_help: bool,
    show_logs: bool,
    show_debug: bool,
    status_message: Option<String>,
    status_time: Option<Instant>,
    
    // Config being edited
    config: InstallConfig,
}

impl InstallerApp {
    pub fn new(config: InstallConfig) -> Result<Self> {
        // Setup terminal
        crossterm::terminal::enable_raw_mode()?;
        crossterm::execute!(std::io::stdout(), crossterm::terminal::EnterAlternateScreen)?;
        let backend = CrosstermBackend::new(std::io::stdout());
        let terminal = Terminal::new(backend)?;
        
        // Initialize i18n
        let resources_dir = dirs::data_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("/usr/share/void-installer"))
            .join("i18n");
        let i18n = LocalizationManager::new(resources_dir)
            .unwrap_or_else(|_| LocalizationManager::new(std::path::PathBuf::from("./i18n")).unwrap());

        // Create screen manager
        let screen_manager = ScreenManager::new();

        Ok(Self {
            terminal,
            theme: Theme::dark(),
            keymap: KeyBindings::new(),
            i18n,
            screen_manager,
            running: true,
            suspended: false,
            installer: None,
            install_handle: None,
            progress_rx: None,
            current_progress: ProgressInfo::default(),
            installation_complete: false,
            install_result: None,
            show_help: false,
            show_logs: false,
            show_debug: false,
            status_message: None,
            status_time: None,
            config,
        })
    }

    /// Run the main event loop
    pub async fn run(&mut self) -> Result<Option<InstallResult>> {
        // Initialize screens
        self.screen_manager.init(&self.config, &self.i18n, &self.theme)?;
        
        // Main loop
        while self.running {
            // Handle installation progress
            if let Some(rx) = &mut self.progress_rx {
                while let Ok(progress) = rx.try_recv() {
                    self.current_progress = progress;
                    self.screen_manager.update_progress(&progress);
                }
            }

            // Check if installation is complete
            if let Some(handle) = &mut self.install_handle {
                if handle.is_finished() {
                    let result = handle.await??;
                    self.install_result = Some(result);
                    self.installation_complete = true;
                    self.install_handle = None;
                    self.show_status("Installation complete! Press Enter to reboot or Esc to exit.");
                }
            }

            // Draw
            self.draw()?;

            // Handle events
            if event::poll(Duration::from_millis(50))? {
                let event = event::read()?;
                self.handle_event(event).await?;
            }

            // Update status message timeout
            if let Some(time) = self.status_time {
                if time.elapsed() > Duration::from_secs(5) {
                    self.status_message = None;
                    self.status_time = None;
                }
            }
        }

        Ok(self.install_result.clone())
    }

    /// Draw the UI
    fn draw(&mut self) -> Result<()> {
        self.terminal.draw(|frame| {
            let area = frame.size();
            
            // Draw current screen
            self.screen_manager.draw(frame, area, &self.theme, &self.i18n);
            
            // Draw overlays
            if self.show_help {
                self.draw_help_overlay(frame, area);
            }
            
            if self.show_logs {
                self.draw_logs_overlay(frame, area);
            }
            
            if self.show_debug {
                self.draw_debug_overlay(frame, area);
            }
            
            // Draw status message
            if let Some(msg) = &self.status_message {
                self.draw_status_bar(frame, area, msg);
            }
            
            // Draw progress indicator if installing
            if self.install_handle.is_some() && !self.installation_complete {
                self.draw_progress_indicator(frame, area);
            }
        })?;
        Ok(())
    }

    /// Handle input events
    async fn handle_event(&mut self, event: Event) -> Result<()> {
        match event {
            Event::Key(key) => self.handle_key(key).await?,
            Event::Resize(_, _) => {
                // Terminal will be resized automatically
            }
            Event::Mouse(_) => {
                // Could handle mouse events
            }
            _ => {}
        }
        Ok(())
    }

    /// Handle key events
    async fn handle_key(&mut self, key: KeyEvent) -> Result<()> {
        // Global keybindings
        if self.keymap.matches(key, Action::Quit) {
            if self.install_handle.is_some() {
                self.show_confirm_dialog("Installation in progress. Really quit?").await?;
            } else {
                self.running = false;
            }
            return Ok(());
        }

        if self.keymap.matches(key, Action::Help) {
            self.show_help = !self.show_help;
            return Ok(());
        }

        if self.keymap.matches(key, Action::Log) {
            self.show_logs = !self.show_logs;
            return Ok(());
        }

        if self.keymap.matches(key, Action::Debug) {
            self.show_debug = !self.show_debug;
            return Ok(());
        }

        if self.keymap.matches(key, Action::Install) && self.install_handle.is_none() && !self.installation_complete {
            self.start_installation().await?;
            return Ok(());
        }

        // Let screen handle the key
        if !self.show_help && !self.show_logs && !self.show_debug {
            self.screen_manager.handle_key(key, &self.keymap, &mut self.config).await?;
        }

        Ok(())
    }

    /// Start the installation process
    async fn start_installation(&mut self) -> Result<()> {
        info!("Starting installation");
        
        let root_dir = std::path::PathBuf::from("/mnt");
        let dry_run = self.config.advanced.dry_run;
        
        let mut installer = Installer::new(self.config.clone(), root_dir, dry_run)?;
        
        // Setup progress channel
        let (tx, rx) = mpsc::channel(100);
        installer.set_progress_channel(tx);
        self.progress_rx = Some(rx);
        
        // Run installation in background
        let handle = tokio::spawn(async move {
            installer.install().await
        });
        
        self.install_handle = Some(handle);
        self.installer = Some(installer);
        self.installation_complete = false;
        self.show_status("Installation started...");
        
        Ok(())
    }

    /// Show a confirmation dialog
    async fn show_confirm_dialog(&mut self, message: &str) -> Result<bool> {
        // Would show a modal dialog
        // For now, just return false
        Ok(false)
    }

    /// Show status message
    fn show_status(&mut self, message: &str) {
        self.status_message = Some(message.to_string());
        self.status_time = Some(Instant::now());
    }

    /// Draw help overlay
    fn draw_help_overlay(&self, frame: &mut ratatui::Frame, area: ratatui::layout::Rect) {
        use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
        use ratatui::layout::{Layout, Constraint, Direction};
        use ratatui::style::{Style, Color};
        
        let help_text = default_help_text()
            .iter()
            .map(|(cat, desc)| {
                if cat.is_empty() {
                    format!("  {}", desc)
                } else {
                    format!("\n{}: {}", cat, desc)
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        
        let popup_area = centered_rect(70, 80, area);
        let block = Block::default()
            .title(" Help (Press ? to close) ")
            .borders(Borders::ALL)
            .border_style(self.theme.border(true))
            .style(self.theme.dialog());
        
        let paragraph = Paragraph::new(help_text)
            .block(block)
            .wrap(Wrap { trim: true })
            .style(self.theme.base());
        
        frame.render_widget(paragraph, popup_area);
    }

    /// Draw logs overlay
    fn draw_logs_overlay(&self, frame: &mut ratatui::Frame, area: ratatui::layout::Rect) {
        use ratatui::widgets::{Block, Borders, Paragraph, Wrap, Scrollbar, ScrollbarOrientation, ScrollbarState};
        use ratatui::layout::{Layout, Constraint, Direction};
        
        // Would read from log file
        let log_content = "Log content would appear here...";
        
        let popup_area = centered_rect(80, 70, area);
        let block = Block::default()
            .title(" Logs (Press Ctrl+l to close) ")
            .borders(Borders::ALL)
            .border_style(self.theme.border(true))
            .style(self.theme.dialog());
        
        let paragraph = Paragraph::new(log_content)
            .block(block)
            .wrap(Wrap { trim: true })
            .style(self.theme.base());
        
        frame.render_widget(paragraph, popup_area);
    }

    /// Draw debug overlay
    fn draw_debug_overlay(&self, frame: &mut ratatui::Frame, area: ratatui::layout::Rect) {
        use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
        
        let debug_info = format!(
            "Config: {:?}\nProgress: {:?}\nInstalling: {}\nComplete: {}",
            self.config, self.current_progress, 
            self.install_handle.is_some(), self.installation_complete
        );
        
        let popup_area = centered_rect(60, 50, area);
        let block = Block::default()
            .title(" Debug (Press F12 to close) ")
            .borders(Borders::ALL)
            .border_style(self.theme.border(true))
            .style(self.theme.dialog());
        
        let paragraph = Paragraph::new(debug_info)
            .block(block)
            .wrap(Wrap { trim: true })
            .style(self.theme.base());
        
        frame.render_widget(paragraph, popup_area);
    }

    /// Draw status bar
    fn draw_status_bar(&self, frame: &mut ratatui::Frame, area: ratatui::layout::Rect, message: &str) {
        use ratatui::widgets::{Block, Borders, Paragraph};
        use ratatui::layout::{Layout, Constraint, Direction, Alignment};
        
        let status_area = ratatui::layout::Rect {
            x: 0,
            y: area.height.saturating_sub(1),
            width: area.width,
            height: 1,
        };
        
        let paragraph = Paragraph::new(message)
            .style(self.theme.info())
            .alignment(Alignment::Center);
        
        frame.render_widget(paragraph, status_area);
    }

    /// Draw progress indicator
    fn draw_progress_indicator(&self, frame: &mut ratatui::Frame, area: ratatui::layout::Rect) {
        use ratatui::widgets::{Block, Borders, Gauge, Paragraph};
        use ratatui::layout::{Layout, Constraint, Direction, Alignment};
        
        let progress_area = ratatui::layout::Rect {
            x: area.width / 4,
            y: area.height / 2,
            width: area.width / 2,
            height: 3,
        };
        
        let progress = self.current_progress.overall_progress;
        let label = format!("{} ({:.0}%)", self.current_progress.message, progress * 100.0);
        
        let gauge = Gauge::default()
            .block(Block::default()
                .title(" Installation Progress ")
                .borders(Borders::ALL)
                .border_style(self.theme.border(true)))
            .gauge_style(self.theme.progress_bar())
            .ratio(progress)
            .label(label);
        
        frame.render_widget(gauge, progress_area);
    }
}

/// Helper to create centered rectangle
fn centered_rect(percent_x: u16, percent_y: u16, r: ratatui::layout::Rect) -> ratatui::layout::Rect {
    let popup_layout = ratatui::layout::Layout::default()
        .direction(ratatui::layout::Direction::Vertical)
        .constraints([
            ratatui::layout::Constraint::Percentage((100 - percent_y) / 2),
            ratatui::layout::Constraint::Percentage(percent_y),
            ratatui::layout::Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);
    
    ratatui::layout::Layout::default()
        .direction(ratatui::layout::Direction::Horizontal)
        .constraints([
            ratatui::layout::Constraint::Percentage((100 - percent_x) / 2),
            ratatui::layout::Constraint::Percentage(percent_x),
            ratatui::layout::Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}

impl Drop for InstallerApp {
    fn drop(&mut self) {
        let _ = crossterm::terminal::disable_raw_mode();
        let _ = crossterm::execute!(std::io::stdout(), crossterm::terminal::LeaveAlternateScreen);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_centered_rect() {
        let area = ratatui::layout::Rect::new(0, 0, 100, 50);
        let rect = centered_rect(50, 50, area);
        assert_eq!(rect.width, 50);
        assert_eq!(rect.height, 25);
        assert_eq!(rect.x, 25);
        assert_eq!(rect.y, 12);
    }
}