use anyhow::Result;
use image::GenericImageView;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tracing::{info, warn};

use rustos_qemu_controller::QemuInstance;
use crate::{TestContext, TestResult};

pub struct DesktopTester {
    ctx: TestContext,
}

impl DesktopTester {
    pub fn new(ctx: TestContext) -> Self {
        Self { ctx }
    }

    async fn boot_to_desktop(&self) -> Result<QemuInstance> {
        let mut qemu = QemuInstance::spawn(
            &self.ctx.iso_path,
            self.ctx.qemu_config.clone(),
            self.ctx.output_dir.clone(),
        )
        .await?;

        qemu.wait_for_boot(self.ctx.boot_timeout.as_secs()).await?;
        qemu.wait_for_login_prompt(self.ctx.boot_timeout.as_secs()).await?;

        qemu.execute_command("root\n", 10).await?;
        qemu.execute_command("\n", 5).await?;

        qemu.execute_command("setup-desktop\n", 30).await.ok();

        Ok(qemu)
    }

    #[allow(dead_code)]
    fn compare_screenshots(
        expected: &PathBuf,
        actual: &PathBuf,
        threshold: f32,
    ) -> Result<bool> {
        let expected_img = image::open(expected)?;
        let actual_img = image::open(actual)?;

        if expected_img.dimensions() != actual_img.dimensions() {
            warn!("Screenshot dimensions differ: expected {:?}, actual {:?}",
                expected_img.dimensions(), actual_img.dimensions());
            return Ok(false);
        }

        let expected_rgb = expected_img.to_rgb8();
        let actual_rgb = actual_img.to_rgb8();

        let mut diff_pixels = 0u64;
        let total_pixels = (expected_rgb.width() * expected_rgb.height()) as u64;

        for (expected_pixel, actual_pixel) in expected_rgb.pixels().zip(actual_rgb.pixels()) {
            let dr = (expected_pixel[0] as i16 - actual_pixel[0] as i16).abs() as u16;
            let dg = (expected_pixel[1] as i16 - actual_pixel[1] as i16).abs() as u16;
            let db = (expected_pixel[2] as i16 - actual_pixel[2] as i16).abs() as u16;

            let diff = ((dr as u32 + dg as u32 + db as u32) / 3) as u8;
            if diff > (255.0 * threshold) as u8 {
                diff_pixels += 1;
            }
        }

        let diff_ratio = diff_pixels as f32 / total_pixels as f32;
        Ok(diff_ratio < threshold)
    }

    pub async fn test_niri_starts(&self) -> TestResult {
        let start = Instant::now();
        let test_name = "niri_starts";

        info!("Starting test: {}", test_name);

        let mut qemu = match self.boot_to_desktop().await {
            Ok(q) => q,
            Err(e) => {
                return TestResult::failed(
                    test_name,
                    start.elapsed(),
                    format!("Boot to desktop failed: {}", e),
                );
            }
        };

        let output = match qemu.execute_command("pidof niri\n", 30).await {
            Ok(o) => o,
            Err(e) => {
                let _ = qemu.shutdown().await;
                return TestResult::failed(test_name, start.elapsed(), format!("pidof niri failed: {}", e))
                    .with_logs(qemu.get_serial_output().await.unwrap_or_default());
            }
        };

        let niri_running = !output.trim().is_empty() && output.trim().parse::<u32>().is_ok();

        let screenshot_path = qemu.screenshot("niri").await.ok();

        let _ = qemu.shutdown().await;

        if niri_running {
            let mut result = TestResult::passed(test_name, start.elapsed())
                .with_logs(qemu.get_serial_output().await.unwrap_or_default());
            if let Some(path) = screenshot_path {
                result = result.with_screenshots(vec![path]);
            }
            result
        } else {
            TestResult::failed(
                test_name,
                start.elapsed(),
                "niri process not found".to_string(),
            )
            .with_logs(qemu.get_serial_output().await.unwrap_or_default())
        }
    }

    pub async fn test_waybar_renders(&self) -> TestResult {
        let start = Instant::now();
        let test_name = "waybar_renders";

        info!("Starting test: {}", test_name);

        let mut qemu = match self.boot_to_desktop().await {
            Ok(q) => q,
            Err(e) => {
                return TestResult::failed(
                    test_name,
                    start.elapsed(),
                    format!("Boot to desktop failed: {}", e),
                );
            }
        };

        let output = match qemu.execute_command("pidof waybar\n", 30).await {
            Ok(o) => o,
            Err(e) => {
                let _ = qemu.shutdown().await;
                return TestResult::failed(test_name, start.elapsed(), format!("pidof waybar failed: {}", e))
                    .with_logs(qemu.get_serial_output().await.unwrap_or_default());
            }
        };

        let waybar_running = !output.trim().is_empty() && output.trim().parse::<u32>().is_ok();

        tokio::time::sleep(Duration::from_secs(2)).await;
        let screenshot_path = qemu.screenshot("waybar").await.ok();

        let _ = qemu.shutdown().await;

        if waybar_running {
            let mut result = TestResult::passed(test_name, start.elapsed())
                .with_logs(qemu.get_serial_output().await.unwrap_or_default());
            if let Some(path) = screenshot_path {
                result = result.with_screenshots(vec![path]);
            }
            result
        } else {
            TestResult::failed(
                test_name,
                start.elapsed(),
                "waybar process not found".to_string(),
            )
            .with_logs(qemu.get_serial_output().await.unwrap_or_default())
        }
    }

    pub async fn test_foot_opens(&self) -> TestResult {
        let start = Instant::now();
        let test_name = "foot_opens";

        info!("Starting test: {}", test_name);

        let mut qemu = match self.boot_to_desktop().await {
            Ok(q) => q,
            Err(e) => {
                return TestResult::failed(
                    test_name,
                    start.elapsed(),
                    format!("Boot to desktop failed: {}", e),
                );
            }
        };

        qemu.execute_command("foot -e true &\n", 10).await.ok();
        tokio::time::sleep(Duration::from_secs(2)).await;

        let output = match qemu.execute_command("pidof foot\n", 10).await {
            Ok(o) => o,
            Err(e) => {
                let _ = qemu.shutdown().await;
                return TestResult::failed(test_name, start.elapsed(), format!("pidof foot failed: {}", e))
                    .with_logs(qemu.get_serial_output().await.unwrap_or_default());
            }
        };

        let foot_running = !output.trim().is_empty() && output.trim().parse::<u32>().is_ok();

        let screenshot_path = qemu.screenshot("foot").await.ok();

        let _ = qemu.shutdown().await;

        if foot_running {
            let mut result = TestResult::passed(test_name, start.elapsed())
                .with_logs(qemu.get_serial_output().await.unwrap_or_default());
            if let Some(path) = screenshot_path {
                result = result.with_screenshots(vec![path]);
            }
            result
        } else {
            TestResult::failed(
                test_name,
                start.elapsed(),
                "foot process not found".to_string(),
            )
            .with_logs(qemu.get_serial_output().await.unwrap_or_default())
        }
    }

    pub async fn test_yamiwall_displays(&self) -> TestResult {
        let start = Instant::now();
        let test_name = "yamiwall_displays";

        info!("Starting test: {}", test_name);

        let mut qemu = match self.boot_to_desktop().await {
            Ok(q) => q,
            Err(e) => {
                return TestResult::failed(
                    test_name,
                    start.elapsed(),
                    format!("Boot to desktop failed: {}", e),
                );
            }
        };

        let output = match qemu.execute_command("pidof yamiwall\n", 30).await {
            Ok(o) => o,
            Err(e) => {
                let _ = qemu.shutdown().await;
                return TestResult::failed(test_name, start.elapsed(), format!("pidof yamiwall failed: {}", e))
                    .with_logs(qemu.get_serial_output().await.unwrap_or_default());
            }
        };

        let yamiwall_running = !output.trim().is_empty() && output.trim().parse::<u32>().is_ok();

        tokio::time::sleep(Duration::from_secs(3)).await;
        let screenshot_path = qemu.screenshot("yamiwall").await.ok();

        let _ = qemu.shutdown().await;

        if yamiwall_running {
            let mut result = TestResult::passed(test_name, start.elapsed())
                .with_logs(qemu.get_serial_output().await.unwrap_or_default());
            if let Some(path) = screenshot_path {
                result = result.with_screenshots(vec![path]);
            }
            result
        } else {
            TestResult::failed(
                test_name,
                start.elapsed(),
                "yamiwall process not found".to_string(),
            )
            .with_logs(qemu.get_serial_output().await.unwrap_or_default())
        }
    }

    pub async fn test_waybar_audio_visualizer(&self) -> TestResult {
        let start = Instant::now();
        let test_name = "waybar_audio_visualizer";

        info!("Starting test: {}", test_name);

        let mut qemu = match self.boot_to_desktop().await {
            Ok(q) => q,
            Err(e) => {
                return TestResult::failed(
                    test_name,
                    start.elapsed(),
                    format!("Boot to desktop failed: {}", e),
                );
            }
        };

        let pipewire_output = match qemu.execute_command("pactl info\n", 10).await {
            Ok(o) => o,
            Err(e) => {
                let _ = qemu.shutdown().await;
                return TestResult::failed(test_name, start.elapsed(), format!("pactl info failed: {}", e))
                    .with_logs(qemu.get_serial_output().await.unwrap_or_default());
            }
        };

        let pipewire_running = pipewire_output.contains("Server Name") && pipewire_output.contains("PulseAudio");

        let waybar_output = match qemu.execute_command("pidof waybar\n", 10).await {
            Ok(o) => o,
            Err(e) => {
                let _ = qemu.shutdown().await;
                return TestResult::failed(test_name, start.elapsed(), format!("pidof waybar failed: {}", e))
                    .with_logs(qemu.get_serial_output().await.unwrap_or_default());
            }
        };

        let waybar_running = !waybar_output.trim().is_empty() && waybar_output.trim().parse::<u32>().is_ok();

        let audio_module_output = match qemu.execute_command("pgrep -f 'waybar.*audio'\n", 10).await {
            Ok(o) => o,
            Err(_) => String::new(),
        };

        let has_audio_module = !audio_module_output.trim().is_empty();

        tokio::time::sleep(Duration::from_secs(2)).await;
        let screenshot_path = qemu.screenshot("waybar_audio").await.ok();

        let _ = qemu.shutdown().await;

        if pipewire_running && waybar_running && has_audio_module {
            let mut result = TestResult::passed(test_name, start.elapsed())
                .with_logs(qemu.get_serial_output().await.unwrap_or_default());
            if let Some(path) = screenshot_path {
                result = result.with_screenshots(vec![path]);
            }
            result
        } else {
            let mut msg = Vec::new();
            if !pipewire_running { msg.push("PipeWire not running"); }
            if !waybar_running { msg.push("waybar not running"); }
            if !has_audio_module { msg.push("waybar audio module not found"); }
            TestResult::failed(test_name, start.elapsed(), msg.join(", "))
                .with_logs(qemu.get_serial_output().await.unwrap_or_default())
        }
    }

    pub async fn test_foot_transparency(&self) -> TestResult {
        let start = Instant::now();
        let test_name = "foot_transparency";

        info!("Starting test: {}", test_name);

        let mut qemu = match self.boot_to_desktop().await {
            Ok(q) => q,
            Err(e) => {
                return TestResult::failed(
                    test_name,
                    start.elapsed(),
                    format!("Boot to desktop failed: {}", e),
                );
            }
        };

        qemu.execute_command("foot -e sh -c 'echo transparency test; sleep 5' &\n", 10).await.ok();
        tokio::time::sleep(Duration::from_secs(3)).await;

        let output = match qemu.execute_command("pidof foot\n", 10).await {
            Ok(o) => o,
            Err(e) => {
                let _ = qemu.shutdown().await;
                return TestResult::failed(test_name, start.elapsed(), format!("pidof foot failed: {}", e))
                    .with_logs(qemu.get_serial_output().await.unwrap_or_default());
            }
        };

        let foot_running = !output.trim().is_empty() && output.trim().parse::<u32>().is_ok();

        let foot_config_check = match qemu.execute_command("cat ~/.config/foot/foot.ini 2>/dev/null | grep -E '(alpha|background)' || echo 'no config'\n", 10).await {
            Ok(o) => o,
            Err(_) => String::new(),
        };

        let has_transparency_config = foot_config_check.contains("alpha") || foot_config_check.contains("background");

        let screenshot_path = qemu.screenshot("foot_transparency").await.ok();

        let _ = qemu.shutdown().await;

        if foot_running && has_transparency_config {
            let mut result = TestResult::passed(test_name, start.elapsed())
                .with_logs(qemu.get_serial_output().await.unwrap_or_default());
            if let Some(path) = screenshot_path {
                result = result.with_screenshots(vec![path]);
            }
            result
        } else {
            let mut msg = Vec::new();
            if !foot_running { msg.push("foot not running"); }
            if !has_transparency_config { msg.push("foot transparency config not found"); }
            TestResult::failed(test_name, start.elapsed(), msg.join(", "))
                .with_logs(qemu.get_serial_output().await.unwrap_or_default())
        }
    }

    pub async fn test_keyboard_shortcuts(&self) -> TestResult {
        let start = Instant::now();
        let test_name = "keyboard_shortcuts";

        info!("Starting test: {}", test_name);

        let mut qemu = match self.boot_to_desktop().await {
            Ok(q) => q,
            Err(e) => {
                return TestResult::failed(
                    test_name,
                    start.elapsed(),
                    format!("Boot to desktop failed: {}", e),
                );
            }
        };

        let niri_config = match qemu.execute_command("cat ~/.config/niri/config.kdl 2>/dev/null | grep -E 'Super\\+Return|Super\\+D' || echo 'not found'\n", 10).await {
            Ok(o) => o,
            Err(_) => String::new(),
        };

        let has_terminal_binding = niri_config.contains("Super+Return") || niri_config.contains("Super-Return");
        let has_launcher_binding = niri_config.contains("Super+D") || niri_config.contains("Super-D");

        let fuzzel_config = match qemu.execute_command("cat ~/.config/fuzzel/fuzzel.ini 2>/dev/null | head -20 || echo 'not found'\n", 10).await {
            Ok(o) => o,
            Err(_) => String::new(),
        };

        let has_fuzzel = !fuzzel_config.contains("not found");

        tokio::time::sleep(Duration::from_secs(2)).await;
        let screenshot_path = qemu.screenshot("keyboard_shortcuts").await.ok();

        let _ = qemu.shutdown().await;

        if has_terminal_binding && has_launcher_binding && has_fuzzel {
            let mut result = TestResult::passed(test_name, start.elapsed())
                .with_logs(qemu.get_serial_output().await.unwrap_or_default());
            if let Some(path) = screenshot_path {
                result = result.with_screenshots(vec![path]);
            }
            result
        } else {
            let mut msg = Vec::new();
            if !has_terminal_binding { msg.push("Super+Return binding not found"); }
            if !has_launcher_binding { msg.push("Super+D binding not found"); }
            if !has_fuzzel { msg.push("fuzzel config not found"); }
            TestResult::failed(test_name, start.elapsed(), msg.join(", "))
                .with_logs(qemu.get_serial_output().await.unwrap_or_default())
        }
    }

    pub async fn test_workspace_switching(&self) -> TestResult {
        let start = Instant::now();
        let test_name = "workspace_switching";

        info!("Starting test: {}", test_name);

        let mut qemu = match self.boot_to_desktop().await {
            Ok(q) => q,
            Err(e) => {
                return TestResult::failed(
                    test_name,
                    start.elapsed(),
                    format!("Boot to desktop failed: {}", e),
                );
            }
        };

        let niri_config = match qemu.execute_command("cat ~/.config/niri/config.kdl 2>/dev/null | grep -E 'Super\\+[1-9]' || echo 'not found'\n", 10).await {
            Ok(o) => o,
            Err(_) => String::new(),
        };

        let mut workspace_bindings = 0;
        for i in 1..=9 {
            if niri_config.contains(&format!("Super+{}", i)) || niri_config.contains(&format!("Super-{}", i)) {
                workspace_bindings += 1;
            }
        }

        let output = match qemu.execute_command("pidof niri\n", 10).await {
            Ok(o) => o,
            Err(e) => {
                let _ = qemu.shutdown().await;
                return TestResult::failed(test_name, start.elapsed(), format!("pidof niri failed: {}", e))
                    .with_logs(qemu.get_serial_output().await.unwrap_or_default());
            }
        };

        let niri_running = !output.trim().is_empty() && output.trim().parse::<u32>().is_ok();

        tokio::time::sleep(Duration::from_secs(2)).await;
        let screenshot_path = qemu.screenshot("workspace_switching").await.ok();

        let _ = qemu.shutdown().await;

        if niri_running && workspace_bindings >= 9 {
            let mut result = TestResult::passed(test_name, start.elapsed())
                .with_logs(qemu.get_serial_output().await.unwrap_or_default());
            if let Some(path) = screenshot_path {
                result = result.with_screenshots(vec![path]);
            }
            result
        } else {
            let mut msg = Vec::new();
            if !niri_running { msg.push("niri not running"); }
            if workspace_bindings < 9 { msg.push(format!("Only {} workspace bindings found", workspace_bindings)); }
            TestResult::failed(test_name, start.elapsed(), msg.join(", "))
                .with_logs(qemu.get_serial_output().await.unwrap_or_default())
        }
    }

    pub async fn test_window_management(&self) -> TestResult {
        let start = Instant::now();
        let test_name = "window_management";

        info!("Starting test: {}", test_name);

        let mut qemu = match self.boot_to_desktop().await {
            Ok(q) => q,
            Err(e) => {
                return TestResult::failed(
                    test_name,
                    start.elapsed(),
                    format!("Boot to desktop failed: {}", e),
                );
            }
        };

        let niri_config = match qemu.execute_command("cat ~/.config/niri/config.kdl 2>/dev/null | grep -E 'floating|fullscreen|tiling|layout' || echo 'not found'\n", 10).await {
            Ok(o) => o,
            Err(_) => String::new(),
        };

        let has_floating = niri_config.contains("floating");
        let has_fullscreen = niri_config.contains("fullscreen");
        let has_tiling = niri_config.contains("tiling") || niri_config.contains("layout");

        let output = match qemu.execute_command("pidof niri\n", 10).await {
            Ok(o) => o,
            Err(e) => {
                let _ = qemu.shutdown().await;
                return TestResult::failed(test_name, start.elapsed(), format!("pidof niri failed: {}", e))
                    .with_logs(qemu.get_serial_output().await.unwrap_or_default());
            }
        };

        let niri_running = !output.trim().is_empty() && output.trim().parse::<u32>().is_ok();

        tokio::time::sleep(Duration::from_secs(2)).await;
        let screenshot_path = qemu.screenshot("window_management").await.ok();

        let _ = qemu.shutdown().await;

        if niri_running && has_floating && has_fullscreen && has_tiling {
            let mut result = TestResult::passed(test_name, start.elapsed())
                .with_logs(qemu.get_serial_output().await.unwrap_or_default());
            if let Some(path) = screenshot_path {
                result = result.with_screenshots(vec![path]);
            }
            result
        } else {
            let mut msg = Vec::new();
            if !niri_running { msg.push("niri not running"); }
            if !has_floating { msg.push("floating window config not found"); }
            if !has_fullscreen { msg.push("fullscreen config not found"); }
            if !has_tiling { msg.push("tiling/layout config not found"); }
            TestResult::failed(test_name, start.elapsed(), msg.join(", "))
                .with_logs(qemu.get_serial_output().await.unwrap_or_default())
        }
    }
}