use std::process::Command;

/// Cross-platform login autostart toggle (macOS LaunchAgent / Windows HKCU Run).
pub fn set_autostart(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let home = dirs::home_dir().ok_or_else(|| "无法定位用户主目录".to_string())?;
        let agents_dir = home.join("Library").join("LaunchAgents");
        let plist_path = agents_dir.join("com.cleanroom.gate-desktop-widget.plist");

        if !enabled {
            if plist_path.exists() {
                std::fs::remove_file(&plist_path)
                    .map_err(|e| format!("移除开机启动项失败: {e}"))?;
            }
            return Ok(());
        }

        let exe = std::env::current_exe()
            .map_err(|e| format!("获取程序路径失败: {e}"))?
            .to_string_lossy()
            .to_string();

        std::fs::create_dir_all(&agents_dir)
            .map_err(|e| format!("创建 LaunchAgents 目录失败: {e}"))?;

        let plist = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>com.cleanroom.gate-desktop-widget</string>
  <key>ProgramArguments</key>
  <array>
    <string>{exe}</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
</dict>
</plist>
"#
        );
        std::fs::write(&plist_path, plist).map_err(|e| format!("写入开机启动项失败: {e}"))?;
        Ok(())
    }

    #[cfg(target_os = "windows")]
    {
        let key_path = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        let value_name = "GateDesktopWidget";
        if enabled {
            let exe = std::env::current_exe()
                .map_err(|e| format!("获取程序路径失败: {e}"))?
                .to_string_lossy()
                .to_string();
            let status = Command::new("reg")
                .args(["add", key_path, "/v", value_name, "/t", "REG_SZ", "/d", &exe, "/f"])
                .status()
                .map_err(|e| format!("写入注册表失败: {e}"))?;
            if !status.success() {
                return Err("写入 Windows 开机启动注册表失败".to_string());
            }
        } else {
            let _ = Command::new("reg")
                .args(["delete", key_path, "/v", value_name, "/f"])
                .status();
        }
        Ok(())
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = enabled;
        Ok(())
    }
}

/// Send an OS-native notification without requiring extra plugins.
pub fn send_os_notification(title: &str, body: &str) {
    #[cfg(target_os = "macos")]
    {
        let t = title.replace('"', "\\\"");
        let b = body.replace('"', "\\\"");
        let script = format!("display notification \"{b}\" with title \"{t}\"");
        let _ = Command::new("osascript").args(["-e", &script]).spawn();
    }

    #[cfg(target_os = "windows")]
    {
        let t = title.replace('\'', "''");
        let b = body.replace('\'', "''");
        let ps = format!(
            "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null; \
             $xml = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02); \
             $nodes = $xml.GetElementsByTagName('text'); \
             $nodes.Item(0).AppendChild($xml.CreateTextNode('{t}')) | Out-Null; \
             $nodes.Item(1).AppendChild($xml.CreateTextNode('{b}')) | Out-Null; \
             $toast = [Windows.UI.Notifications.ToastNotification]::new($xml); \
             [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('GateDesktopWidget').Show($toast)"
        );
        let _ = Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
            .spawn();
    }
}

/// Detect whether the active foreground app is currently fullscreen.
pub fn is_foreground_fullscreen() -> bool {
    #[cfg(target_os = "macos")]
    {
        let script = r#"tell application "System Events"
            set frontProc to first application process whose frontmost is true
            if (count of windows of frontProc) > 0 then
                return value of attribute "AXFullScreen" of window 1 of frontProc
            end if
        end tell
        return false"#;
        if let Ok(output) = Command::new("osascript").args(["-e", script]).output() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            return stdout.trim().eq_ignore_ascii_case("true");
        }
        false
    }

    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}
