//! Internationalization support for the installer

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use anyhow::{Context, Result};
use fluent::{FluentResource, FluentBundle};
use fluent_bundle::FluentArgs;
use unic_langid::LanguageIdentifier;
use tracing::{debug, info, warn};

use crate::config::*;

/// Supported languages
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Language {
    En,
    Es,
    Fr,
    De,
    Pt,
    Ru,
    Zh,
    Ja,
    Ko,
    It,
    Nl,
    Pl,
    Tr,
    Ar,
    He,
}

impl Language {
    pub fn code(&self) -> &'static str {
        match self {
            Language::En => "en",
            Language::Es => "es",
            Language::Fr => "fr",
            Language::De => "de",
            Language::Pt => "pt",
            Language::Ru => "ru",
            Language::Zh => "zh",
            Language::Ja => "ja",
            Language::Ko => "ko",
            Language::It => "it",
            Language::Nl => "nl",
            Language::Pl => "pl",
            Language::Tr => "tr",
            Language::Ar => "ar",
            Language::He => "he",
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Language::En => "English",
            Language::Es => "Español",
            Language::Fr => "Français",
            Language::De => "Deutsch",
            Language::Pt => "Português",
            Language::Ru => "Русский",
            Language::Zh => "中文",
            Language::Ja => "日本語",
            Language::Ko => "한국어",
            Language::It => "Italiano",
            Language::Nl => "Nederlands",
            Language::Pl => "Polski",
            Language::Tr => "Türkçe",
            Language::Ar => "العربية",
            Language::He => "עברית",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code.to_lowercase().as_str() {
            "en" => Some(Language::En),
            "es" => Some(Language::Es),
            "fr" => Some(Language::Fr),
            "de" => Some(Language::De),
            "pt" => Some(Language::Pt),
            "ru" => Some(Language::Ru),
            "zh" => Some(Language::Zh),
            "ja" => Some(Language::Ja),
            "ko" => Some(Language::Ko),
            "it" => Some(Language::It),
            "nl" => Some(Language::Nl),
            "pl" => Some(Language::Pl),
            "tr" => Some(Language::Tr),
            "ar" => Some(Language::Ar),
            "he" => Some(Language::He),
            _ => None,
        }
    }

    pub fn all() -> Vec<Language> {
        vec![
            Language::En, Language::Es, Language::Fr, Language::De,
            Language::Pt, Language::Ru, Language::Zh, Language::Ja,
            Language::Ko, Language::It, Language::Nl, Language::Pl,
            Language::Tr, Language::Ar, Language::He,
        ]
    }
}

impl Default for Language {
    fn default() -> Self {
        Language::En
    }
}

impl std::str::FromStr for Language {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self> {
        Language::from_code(s).ok_or_else(|| anyhow::anyhow!("Unknown language: {}", s))
    }
}

/// Localization manager
pub struct LocalizationManager {
    bundles: HashMap<Language, FluentBundle<FluentResource>>,
    current_language: Language,
    fallback_language: Language,
    resources_dir: PathBuf,
}

impl LocalizationManager {
    pub fn new(resources_dir: PathBuf) -> Result<Self> {
        let mut manager = Self {
            bundles: HashMap::new(),
            current_language: Language::En,
            fallback_language: Language::En,
            resources_dir,
        };

        manager.load_all_languages()?;
        Ok(manager)
    }

    fn load_all_languages(&mut self) -> Result<()> {
        for lang in Language::all() {
            if let Ok(bundle) = self.load_language(lang) {
                self.bundles.insert(lang, bundle);
            } else {
                warn!("Failed to load language: {:?}", lang);
            }
        }

        // Ensure fallback is loaded
        if !self.bundles.contains_key(&self.fallback_language) {
            if let Ok(bundle) = self.load_language(self.fallback_language) {
                self.bundles.insert(self.fallback_language, bundle);
            }
        }

        Ok(())
    }

    fn load_language(&self, lang: Language) -> Result<FluentBundle<FluentResource>> {
        let lang_code = lang.code();
        let mut bundle = FluentBundle::new(vec![lang_code.parse()?]);

        // Load main installer strings
        let main_path = self.resources_dir.join(format!("{}.ftl", lang_code));
        if main_path.exists() {
            let content = std::fs::read_to_string(&main_path)?;
            let resource = content.parse()?;
            bundle.add_resource(resource)?;
        }

        // Load step-specific strings
        let steps_dir = self.resources_dir.join("steps");
        if steps_dir.exists() {
            for entry in std::fs::read_dir(&steps_dir)? {
                let entry = entry?;
                let path = entry.path();
                if path.extension().map(|e| e == "ftl").unwrap_or(false) {
                    let content = std::fs::read_to_string(&path)?;
                    let resource = content.parse()?;
                    bundle.add_resource(resource)?;
                }
            }
        }

        Ok(bundle)
    }

    pub fn set_language(&mut self, lang: Language) -> Result<()> {
        if self.bundles.contains_key(&lang) {
            self.current_language = lang;
            info!("Language set to {:?}", lang);
            Ok(())
        } else {
            Err(anyhow::anyhow!("Language not available: {:?}", lang))
        }
    }

    pub fn current_language(&self) -> Language {
        self.current_language
    }

    pub fn available_languages(&self) -> Vec<Language> {
        self.bundles.keys().copied().collect()
    }

    /// Get localized string
    pub fn t(&self, key: &str) -> String {
        self.t_with_args(key, &[])
    }

    /// Get localized string with arguments
    pub fn t_with_args(&self, key: &str, args: &[(&str, &str)]) -> String {
        let bundle = self.bundles.get(&self.current_language)
            .or_else(|| self.bundles.get(&self.fallback_language));

        if let Some(bundle) = bundle {
            let mut fluent_args = FluentArgs::new();
            for (k, v) in args {
                fluent_args.set(k, v);
            }

            if let Some(msg) = bundle.get_message(key) {
                if let Some(pattern) = msg.value() {
                    let mut errors = vec![];
                    let result = bundle.format_pattern(pattern, Some(&fluent_args), &mut errors);
                    if errors.is_empty() {
                        return result.to_string();
                    }
                }
            }
        }

        // Fallback to key
        key.to_string()
    }

    /// Get localized string for step
    pub fn step_name(&self, step_id: &str) -> String {
        self.t(&format!("step-{}-name", step_id))
    }

    pub fn step_description(&self, step_id: &str) -> String {
        self.t(&format!("step-{}-desc", step_id))
    }

    /// Get keyboard layout name
    pub fn keyboard_layout(&self, layout: &str) -> String {
        self.t_with_args(&format!("keyboard-layout-{}", layout), &[])
    }

    /// Get filesystem name
    pub fn filesystem_name(&self, fs: &str) -> String {
        self.t_with_args(&format!("fs-{}", fs), &[])
    }

    /// Get timezone name
    pub fn timezone_name(&self, tz: &str) -> String {
        self.t_with_args(&format!("tz-{}", tz.replace('/', "-")), &[])
    }

    /// Get error message
    pub fn error(&self, key: &str) -> String {
        self.t(&format!("error-{}", key))
    }
}

/// Localization resource generator
pub struct ResourceGenerator {
    resources_dir: PathBuf,
}

impl ResourceGenerator {
    pub fn new(resources_dir: PathBuf) -> Self {
        Self { resources_dir }
    }

    pub fn generate_all(&self) -> Result<()> {
        std::fs::create_dir_all(&self.resources_dir)?;
        std::fs::create_dir_all(self.resources_dir.join("steps"))?;

        for lang in Language::all() {
            self.generate_language(lang)?;
        }

        Ok(())
    }

    fn generate_language(&self, lang: Language) -> Result<()> {
        let content = match lang {
            Language::En => self.english_strings(),
            Language::Es => self.spanish_strings(),
            Language::Fr => self.french_strings(),
            Language::De => self.german_strings(),
            Language::Pt => self.portuguese_strings(),
            Language::Ru => self.russian_strings(),
            Language::Zh => self.chinese_strings(),
            Language::Ja => self.japanese_strings(),
            Language::Ko => self.korean_strings(),
            Language::It => self.italian_strings(),
            Language::Nl => self.dutch_strings(),
            Language::Pl => self.polish_strings(),
            Language::Tr => self.turkish_strings(),
            Language::Ar => self.arabic_strings(),
            Language::He => self.hebrew_strings(),
        };

        let path = self.resources_dir.join(format!("{}.ftl", lang.code()));
        std::fs::write(path, content)?;

        // Generate step-specific files
        self.generate_step_files(lang)?;

        Ok(())
    }

    fn generate_step_files(&self, lang: Language) -> Result<()> {
        let steps_dir = self.resources_dir.join("steps");
        
        // Partitioning step
        let partition_content = match lang {
            Language::En => r#"
step-disk-name = "Disk Partitioning"
step-disk-desc = "Partition the target disk and configure RAID/LVM"
disk-select = "Select target disk"
disk-wipe = "Wipe disk before partitioning"
disk-wipe-method = "Wipe method"
disk-partition-scheme = "Partition scheme"
disk-add-partition = "Add partition"
disk-partition-name = "Partition name"
disk-partition-role = "Partition role"
disk-partition-size = "Partition size"
disk-partition-fs = "Filesystem"
disk-partition-mountpoint = "Mount point"
disk-partition-encrypt = "Encrypt this partition"
disk-partition-lvm = "Use LVM"
disk-partition-raid = "RAID configuration"
"#,
            Language::Es => r#"
step-disk-name = "Particionado de Disco"
step-disk-desc = "Particionar el disco objetivo y configurar RAID/LVM"
disk-select = "Seleccionar disco objetivo"
disk-wipe = "Borrar disco antes de particionar"
disk-wipe-method = "Método de borrado"
disk-partition-scheme = "Esquema de partición"
disk-add-partition = "Añadir partición"
disk-partition-name = "Nombre de partición"
disk-partition-role = "Rol de partición"
disk-partition-size = "Tamaño de partición"
disk-partition-fs = "Sistema de archivos"
disk-partition-mountpoint = "Punto de montaje"
disk-partition-encrypt = "Cifrar esta partición"
disk-partition-lvm = "Usar LVM"
disk-partition-raid = "Configuración RAID"
"#,
            _ => r#"
step-disk-name = "Disk Partitioning"
step-disk-desc = "Partition the target disk and configure RAID/LVM"
"#,
        };

        std::fs::write(steps_dir.join(format!("disk-{}.ftl", lang.code())), partition_content)?;

        // More step files would be generated similarly...
        Ok(())
    }

    fn english_strings(&self) -> String {
        r#"
# Main installer strings
installer-title = "Void Linux Installer"
installer-welcome = "Welcome to the Void Linux Installer"
installer-language = "Select Language"
installer-keyboard = "Keyboard Layout"
installer-network = "Network Configuration"
installer-disk = "Disk Partitioning"
installer-filesystem = "Filesystem Selection"
installer-encryption = "Encryption Setup"
installer-bootloader = "Bootloader Installation"
installer-users = "User Accounts"
installer-system = "System Configuration"
installer-packages = "Package Selection"
installer-summary = "Installation Summary"
installer-confirm = "Confirm Installation"
installer-installing = "Installing..."
installer-complete = "Installation Complete"
installer-reboot = "Reboot Now"
installer-cancel = "Cancel"
installer-back = "Back"
installer-next = "Next"
installer-finish = "Finish"
installer-error = "Error"
installer-warning = "Warning"
installer-info = "Information"
installer-yes = "Yes"
installer-no = "No"
installer-ok = "OK"
installer-retry = "Retry"
installer-skip = "Skip"

# Keyboard layouts
keyboard-layout-us = "US English"
keyboard-layout-uk = "UK English"
keyboard-layout-de = "German"
keyboard-layout-fr = "French"
keyboard-layout-es = "Spanish"
keyboard-layout-it = "Italian"
keyboard-layout-pt = "Portuguese"
keyboard-layout-ru = "Russian"
keyboard-layout-jp = "Japanese"
keyboard-layout-kr = "Korean"
keyboard-layout-cn = "Chinese"

# Filesystems
fs-ext4 = "ext4"
fs-btrfs = "Btrfs"
fs-xfs = "XFS"
fs-f2fs = "F2FS"
fs-zfs = "ZFS"
fs-fat32 = "FAT32"
fs-swap = "Swap"

# Partition roles
role-bios-boot = "BIOS Boot"
role-efi = "EFI System Partition"
role-root = "Root (/)"
role-home = "Home (/home)"
role-var = "Var (/var)"
role-var-log = "Var Log (/var/log)"
role-swap = "Swap"
role-boot = "Boot (/boot)"
role-data = "Data"

# Encryption
encryption-luks2 = "LUKS2"
encryption-argon2 = "Argon2"
encryption-passphrase = "Encryption Passphrase"
encryption-confirm = "Confirm Passphrase"
encryption-keyfile = "Key File"
encryption-algorithm = "Encryption Algorithm"
encryption-hash = "Hash Algorithm"
encryption-iterations = "Iterations"

# Bootloaders
bootloader-grub2 = "GRUB2"
bootloader-systemd-boot = "systemd-boot"
bootloader-refind = "rEFInd"
bootloader-limine = "Limine"
bootloader-bios = "BIOS"
bootloader-uefi = "UEFI"
bootloader-device = "Bootloader Device"
bootloader-efi-partition = "EFI Partition"
bootloader-timeout = "Boot Timeout"
bootloader-kernel-params = "Kernel Parameters"

# Users
user-root = "Root Account"
user-root-password = "Root Password"
user-root-lock = "Lock Root Account"
user-create = "Create User"
user-username = "Username"
user-fullname = "Full Name"
user-password = "Password"
user-confirm-password = "Confirm Password"
user-shell = "Login Shell"
user-groups = "Additional Groups"
user-sudo = "Grant sudo access"
user-ssh-keys = "SSH Keys"

# System
system-hostname = "Hostname"
system-timezone = "Timezone"
system-locale = "Locale"
system-keymap = "Keymap"
system-hardware-clock = "Hardware Clock"
system-ntp = "NTP Synchronization"
system-services = "Services"

# Packages
packages-profile = "Package Profile"
packages-profile-minimal = "Minimal"
packages-profile-base = "Base System"
packages-profile-desktop = "Desktop"
packages-profile-server = "Server"
packages-profile-devel = "Development"
packages-profile-custom = "Custom"
packages-additional = "Additional Packages"
packages-exclude = "Exclude Packages"
packages-repositories = "Repositories"

# Summary
summary-title = "Installation Summary"
summary-keyboard = "Keyboard: {layout}"
summary-network = "Network: {method}"
summary-disk = "Disk: {device}"
summary-filesystem = "Filesystem: {fs}"
summary-encryption = "Encryption: {encryption}"
summary-bootloader = "Bootloader: {bootloader}"
summary-users = "Users: {count}"
system-hostname-label = "Hostname: {hostname}"
system-timezone-label = "Timezone: {timezone}"
system-locale-label = "Locale: {locale}"
packages-profile-label = "Profile: {profile}"
packages-count-label = "Packages: {count}"

# Errors
error-disk-not-found = "Disk not found: {device}"
error-partition-failed = "Partitioning failed: {reason}"
error-filesystem-failed = "Filesystem creation failed: {reason}"
error-mount-failed = "Mount failed: {reason}"
error-network-failed = "Network configuration failed: {reason}"
error-package-failed = "Package installation failed: {reason}"
error-user-failed = "User creation failed: {reason}"
error-bootloader-failed = "Bootloader installation failed: {reason}"
error-encryption-failed = "Encryption setup failed: {reason}"
error-invalid-input = "Invalid input: {field} - {reason}"
error-insufficient-space = "Insufficient disk space: need {need}, have {have}"
error-cancelled = "Installation cancelled by user"
"#.to_string()
    }

    fn spanish_strings(&self) -> String {
        r#"
# Main installer strings
installer-title = "Instalador de Void Linux"
installer-welcome = "Bienvenido al Instalador de Void Linux"
installer-language = "Seleccionar Idioma"
installer-keyboard = "Distribución de Teclado"
installer-network = "Configuración de Red"
installer-disk = "Particionado de Disco"
installer-filesystem = "Selección de Sistema de Archivos"
installer-encryption = "Configuración de Cifrado"
installer-bootloader = "Instalación del Gestor de Arranque"
installer-users = "Cuentas de Usuario"
installer-system = "Configuración del Sistema"
installer-packages = "Selección de Paquetes"
installer-summary = "Resumen de la Instalación"
installer-confirm = "Confirmar Instalación"
installer-installing = "Instalando..."
installer-complete = "Instalación Completada"
installer-reboot = "Reiniciar Ahora"
installer-cancel = "Cancelar"
installer-back = "Atrás"
installer-next = "Siguiente"
installer-finish = "Finalizar"
installer-error = "Error"
installer-warning = "Advertencia"
installer-info = "Información"
installer-yes = "Sí"
installer-no = "No"
installer-ok = "Aceptar"
installer-retry = "Reintentar"
installer-skip = "Omitir"

# Keyboard layouts
keyboard-layout-us = "Inglés (EE. UU.)"
keyboard-layout-es = "Español"
keyboard-layout-es-latam = "Español (Latinoamérica)"
keyboard-layout-fr = "Francés"
keyboard-layout-de = "Alemán"
keyboard-layout-it = "Italiano"
keyboard-layout-pt = "Portugués"
keyboard-layout-pt-br = "Portugués (Brasil)"

# Filesystems
fs-ext4 = "ext4"
fs-btrfs = "Btrfs"
fs-xfs = "XFS"
fs-f2fs = "F2FS"
fs-fat32 = "FAT32"
fs-swap = "Swap"

# Partition roles
role-bios-boot = "Arranque BIOS"
role-efi = "Partición de Sistema EFI"
role-root = "Raíz (/)"
role-home = "Home (/home)"
role-var = "Var (/var)"
role-var-log = "Var Log (/var/log)"
role-swap = "Swap"
role-boot = "Arranque (/boot)"
role-data = "Datos"

# Errors
error-disk-not-found = "Disco no encontrado: {device}"
error-partition-failed = "Falló el particionado: {reason}"
error-filesystem-failed = "Falló la creación del sistema de archivos: {reason}"
error-mount-failed = "Falló el montaje: {reason}"
error-network-failed = "Falló la configuración de red: {reason}"
error-package-failed = "Falló la instalación de paquetes: {reason}"
error-user-failed = "Falló la creación de usuario: {reason}"
error-bootloader-failed = "Falló la instalación del gestor de arranque: {reason}"
error-encryption-failed = "Falló la configuración de cifrado: {reason}"
error-invalid-input = "Entrada inválida: {field} - {reason}"
error-insufficient-space = "Espacio en disco insuficiente: se necesita {need}, hay {have}"
error-cancelled = "Instalación cancelada por el usuario"
"#.to_string()
    }

    fn french_strings(&self) -> String {
        r#"
installer-title = "Installateur Void Linux"
installer-welcome = "Bienvenue dans l'installateur Void Linux"
installer-language = "Sélectionner la langue"
installer-keyboard = "Disposition du clavier"
installer-network = "Configuration réseau"
installer-disk = "Partitionnement du disque"
installer-filesystem = "Sélection du système de fichiers"
installer-encryption = "Configuration du chiffrement"
installer-bootloader = "Installation du chargeur de démarrage"
installer-users = "Comptes utilisateur"
installer-system = "Configuration du système"
installer-packages = "Sélection des paquets"
installer-summary = "Résumé de l'installation"
installer-confirm = "Confirmer l'installation"
installer-installing = "Installation en cours..."
installer-complete = "Installation terminée"
installer-reboot = "Redémarrer maintenant"
installer-cancel = "Annuler"
installer-back = "Précédent"
installer-next = "Suivant"
installer-finish = "Terminer"
installer-error = "Erreur"
installer-warning = "Avertissement"
installer-info = "Information"
installer-yes = "Oui"
installer-no = "Non"
installer-ok = "OK"
installer-retry = "Réessayer"
installer-skip = "Ignorer"
"#.to_string()
    }

    fn german_strings(&self) -> String {
        r#"
installer-title = "Void Linux Installer"
installer-welcome = "Willkommen beim Void Linux Installer"
installer-language = "Sprache auswählen"
installer-keyboard = "Tastaturlayout"
installer-network = "Netzwerkkonfiguration"
installer-disk = "Festplattenpartitionierung"
installer-filesystem = "Dateisystemauswahl"
installer-encryption = "Verschlüsselungseinrichtung"
installer-bootloader = "Bootloader-Installation"
installer-users = "Benutzerkonten"
installer-system = "Systemkonfiguration"
installer-packages = "Paketauswahl"
installer-summary = "Installationszusammenfassung"
installer-confirm = "Installation bestätigen"
installer-installing = "Installiere..."
installer-complete = "Installation abgeschlossen"
installer-reboot = "Jetzt neustarten"
installer-cancel = "Abbrechen"
installer-back = "Zurück"
installer-next = "Weiter"
installer-finish = "Beenden"
installer-error = "Fehler"
installer-warning = "Warnung"
installer-info = "Information"
installer-yes = "Ja"
installer-no = "Nein"
installer-ok = "OK"
installer-retry = "Wiederholen"
installer-skip = "Überspringen"
"#.to_string()
    }

    fn portuguese_strings(&self) -> String {
        r#"
installer-title = "Instalador Void Linux"
installer-welcome = "Bem-vindo ao Instalador Void Linux"
installer-language = "Selecionar Idioma"
installer-keyboard = "Layout do Teclado"
installer-network = "Configuração de Rede"
installer-disk = "Particionamento de Disco"
installer-filesystem = "Seleção de Sistema de Arquivos"
installer-encryption = "Configuração de Criptografia"
installer-bootloader = "Instalação do Carregador de Inicialização"
installer-users = "Contas de Usuário"
installer-system = "Configuração do Sistema"
installer-packages = "Seleção de Pacotes"
installer-summary = "Resumo da Instalação"
installer-confirm = "Confirmar Instalação"
installer-installing = "Instalando..."
installer-complete = "Instalação Concluída"
installer-reboot = "Reiniciar Agora"
installer-cancel = "Cancelar"
installer-back = "Voltar"
installer-next = "Próximo"
installer-finish = "Finalizar"
installer-error = "Erro"
installer-warning = "Aviso"
installer-info = "Informação"
installer-yes = "Sim"
installer-no = "Não"
installer-ok = "OK"
installer-retry = "Tentar Novamente"
installer-skip = "Pular"
"#.to_string()
    }

    fn russian_strings(&self) -> String {
        r#"
installer-title = "Установщик Void Linux"
installer-welcome = "Добро пожаловать в установщик Void Linux"
installer-language = "Выбрать язык"
installer-keyboard = "Раскладка клавиатуры"
installer-network = "Настройка сети"
installer-disk = "Разметка диска"
installer-filesystem = "Выбор файловой системы"
installer-encryption = "Настройка шифрования"
installer-bootloader = "Установка загрузчика"
installer-users = "Учетные записи пользователей"
installer-system = "Настройка системы"
installer-packages = "Выбор пакетов"
installer-summary = "Сводка установки"
installer-confirm = "Подтвердить установку"
installer-installing = "Установка..."
installer-complete = "Установка завершена"
installer-reboot = "Перезагрузить сейчас"
installer-cancel = "Отмена"
installer-back = "Назад"
installer-next = "Далее"
installer-finish = "Готово"
installer-error = "Ошибка"
installer-warning = "Предупреждение"
installer-info = "Информация"
installer-yes = "Да"
installer-no = "Нет"
installer-ok = "ОК"
installer-retry = "Повторить"
installer-skip = "Пропустить"
"#.to_string()
    }

    fn chinese_strings(&self) -> String {
        r#"
installer-title = "Void Linux 安装程序"
installer-welcome = "欢迎使用 Void Linux 安装程序"
installer-language = "选择语言"
installer-keyboard = "键盘布局"
installer-network = "网络配置"
installer-disk = "磁盘分区"
installer-filesystem = "文件系统选择"
installer-encryption = "加密设置"
installer-bootloader = "引导程序安装"
installer-users = "用户账户"
installer-system = "系统配置"
installer-packages = "软件包选择"
installer-summary = "安装摘要"
installer-confirm = "确认安装"
installer-installing = "正在安装..."
installer-complete = "安装完成"
installer-reboot = "立即重启"
installer-cancel = "取消"
installer-back = "上一步"
installer-next = "下一步"
installer-finish = "完成"
installer-error = "错误"
installer-warning = "警告"
installer-info = "信息"
installer-yes = "是"
installer-no = "否"
installer-ok = "确定"
installer-retry = "重试"
installer-skip = "跳过"
"#.to_string()
    }

    fn japanese_strings(&self) -> String {
        r#"
installer-title = "Void Linux インストーラー"
installer-welcome = "Void Linux インストーラーへようこそ"
installer-language = "言語を選択"
installer-keyboard = "キーボードレイアウト"
installer-network = "ネットワーク設定"
installer-disk = "ディスクパーティション"
installer-filesystem = "ファイルシステム選択"
installer-encryption = "暗号化設定"
installer-bootloader = "ブートローダーインストール"
installer-users = "ユーザーアカウント"
installer-system = "システム設定"
installer-packages = "パッケージ選択"
installer-summary = "インストール概要"
installer-confirm = "インストール確認"
installer-installing = "インストール中..."
installer-complete = "インストール完了"
installer-reboot = "今すぐ再起動"
installer-cancel = "キャンセル"
installer-back = "戻る"
installer-next = "次へ"
installer-finish = "完了"
installer-error = "エラー"
installer-warning = "警告"
installer-info = "情報"
installer-yes = "はい"
installer-no = "いいえ"
installer-ok = "OK"
installer-retry = "再試行"
installer-skip = "スキップ"
"#.to_string()
    }

    fn korean_strings(&self) -> String {
        r#"
installer-title = "Void Linux 설치 프로그램"
installer-welcome = "Void Linux 설치 프로그램에 오신 것을 환영합니다"
installer-language = "언어 선택"
installer-keyboard = "키보드 레이아웃"
installer-network = "네트워크 설정"
installer-disk = "디스크 파티션"
installer-filesystem = "파일 시스템 선택"
installer-encryption = "암호화 설정"
installer-bootloader = "부트로더 설치"
installer-users = "사용자 계정"
installer-system = "시스템 설정"
installer-packages = "패키지 선택"
installer-summary = "설치 요약"
installer-confirm = "설치 확인"
installer-installing = "설치 중..."
installer-complete = "설치 완료"
installer-reboot = "지금 다시 시작"
installer-cancel = "취소"
installer-back = "뒤로"
installer-next = "다음"
installer-finish = "완료"
installer-error = "오류"
installer-warning = "경고"
installer-info = "정보"
installer-yes = "예"
installer-no = "아니오"
installer-ok = "확인"
installer-retry = "다시 시도"
installer-skip = "건너뛰기"
"#.to_string()
    }

    fn italian_strings(&self) -> String {
        r#"
installer-title = "Installatore Void Linux"
installer-welcome = "Benvenuto nell'installatore Void Linux"
installer-language = "Seleziona lingua"
installer-keyboard = "Layout tastiera"
installer-network = "Configurazione rete"
installer-disk = "Partizionamento disco"
installer-filesystem = "Selezione filesystem"
installer-encryption = "Configurazione crittografia"
installer-bootloader = "Installazione bootloader"
installer-users = "Account utente"
installer-system = "Configurazione sistema"
installer-packages = "Selezione pacchetti"
installer-summary = "Riepilogo installazione"
installer-confirm = "Conferma installazione"
installer-installing = "Installazione in corso..."
installer-complete = "Installazione completata"
installer-reboot = "Riavvia ora"
installer-cancel = "Annulla"
installer-back = "Indietro"
installer-next = "Avanti"
installer-finish = "Fine"
installer-error = "Errore"
installer-warning = "Avviso"
installer-info = "Informazione"
installer-yes = "Sì"
installer-no = "No"
installer-ok = "OK"
installer-retry = "Riprova"
installer-skip = "Salta"
"#.to_string()
    }

    fn dutch_strings(&self) -> String {
        r#"
installer-title = "Void Linux Installer"
installer-welcome = "Welkom bij de Void Linux Installer"
installer-language = "Taal selecteren"
installer-keyboard = "Toetsenbordindeling"
installer-network = "Netwerkconfiguratie"
installer-disk = "Schijfpartitionering"
installer-filesystem = "Bestandssysteemselectie"
installer-encryption = "Versleutelingsinstellingen"
installer-bootloader = "Bootloader-installatie"
installer-users = "Gebruikersaccounts"
installer-system = "Systeemconfiguratie"
installer-packages = "Pakketselectie"
installer-summary = "Installatiesamenvatting"
installer-confirm = "Installatie bevestigen"
installer-installing = "Installeren..."
installer-complete = "Installatie voltooid"
installer-reboot = "Nu herstarten"
installer-cancel = "Annuleren"
installer-back = "Terug"
installer-next = "Volgende"
installer-finish = "Klaar"
installer-error = "Fout"
installer-warning = "Waarschuwing"
installer-info = "Informatie"
installer-yes = "Ja"
installer-no = "Nee"
installer-ok = "OK"
installer-retry = "Opnieuw proberen"
installer-skip = "Overslaan"
"#.to_string()
    }

    fn polish_strings(&self) -> String {
        r#"
installer-title = "Instalator Void Linux"
installer-welcome = "Witamy w instalatorze Void Linux"
installer-language = "Wybierz język"
installer-keyboard = "Układ klawiatury"
installer-network = "Konfiguracja sieci"
installer-disk = "Partycjonowanie dysku"
installer-filesystem = "Wybór systemu plików"
installer-encryption = "Konfiguracja szyfrowania"
installer-bootloader = "Instalacja bootloadera"
installer-users = "Konta użytkowników"
installer-system = "Konfiguracja systemu"
installer-packages = "Wybór pakietów"
installer-summary = "Podsumowanie instalacji"
installer-confirm = "Potwierdź instalację"
installer-installing = "Instalowanie..."
installer-complete = "Instalacja zakończona"
installer-reboot = "Uruchom ponownie teraz"
installer-cancel = "Anuluj"
installer-back = "Wstecz"
installer-next = "Dalej"
installer-finish = "Zakończ"
installer-error = "Błąd"
installer-warning = "Ostrzeżenie"
installer-info = "Informacja"
installer-yes = "Tak"
installer-no = "Nie"
installer-ok = "OK"
installer-retry = "Spróbuj ponownie"
installer-skip = "Pomiń"
"#.to_string()
    }

    fn turkish_strings(&self) -> String {
        r#"
installer-title = "Void Linux Kurulumu"
installer-welcome = "Void Linux Kurulumuna Hoş Geldiniz"
installer-language = "Dil Seçin"
installer-keyboard = "Klavye Düzeni"
installer-network = "Ağ Yapılandırması"
installer-disk = "Disk Bölümleme"
installer-filesystem = "Dosya Sistemi Seçimi"
installer-encryption = "Şifreleme Kurulumu"
installer-bootloader = "Önyükleyici Kurulumu"
installer-users = "Kullanıcı Hesapları"
installer-system = "Sistem Yapılandırması"
installer-packages = "Paket Seçimi"
installer-summary = "Kurulum Özeti"
installer-confirm = "Kurulumu Onayla"
installer-installing = "Kuruluyor..."
installer-complete = "Kurulum Tamamlandı"
installer-reboot = "Şimdi Yeniden Başlat"
installer-cancel = "İptal"
installer-back = "Geri"
installer-next = "İleri"
installer-finish = "Bitir"
installer-error = "Hata"
installer-warning = "Uyarı"
installer-info = "Bilgi"
installer-yes = "Evet"
installer-no = "Hayır"
installer-ok = "Tamam"
installer-retry = "Tekrar Dene"
installer-skip = "Atla"
"#.to_string()
    }

    fn arabic_strings(&self) -> String {
        r#"
installer-title = "برنامج تثبيت Void Linux"
installer-welcome = "مرحباً بك في برنامج تثبيت Void Linux"
installer-language = "اختر اللغة"
installer-keyboard = "تخطيط لوحة المفاتيح"
installer-network = "تكوين الشبكة"
installer-disk = "تقسيم القرص"
installer-filesystem = "اختيار نظام الملفات"
installer-encryption = "إعداد التشفير"
installer-bootloader = "تثبيت محمل الإقلاع"
installer-users = "حسابات المستخدمين"
installer-system = "تكوين النظام"
installer-packages = "اختيار الحزم"
installer-summary = "ملخص التثبيت"
installer-confirm = "تأكيد التثبيت"
installer-installing = "جاري التثبيت..."
installer-complete = "اكتمل التثبيت"
installer-reboot = "إعادة التشغيل الآن"
installer-cancel = "إلغاء"
installer-back = "السابق"
installer-next = "التالي"
installer-finish = "انتهاء"
installer-error = "خطأ"
installer-warning = "تحذير"
installer-info = "معلومات"
installer-yes = "نعم"
installer-no = "لا"
installer-ok = "موافق"
installer-retry = "إعادة المحاولة"
installer-skip = "تخطي"
"#.to_string()
    }

    fn hebrew_strings(&self) -> String {
        r#"
installer-title = "מתקין Void Linux"
installer-welcome = "ברוך הבא למתקין Void Linux"
installer-language = "בחר שפה"
installer-keyboard = "פריסת מקלדת"
installer-network = "תצורת רשת"
installer-disk = "חלוקת דיסק"
installer-filesystem = "בחירת מערכת קבצים"
installer-encryption = "הגדרת הצפנה"
installer-bootloader = "התקנת מאתחל"
installer-users = "חשבונות משתמשים"
installer-system = "תצורת מערכת"
installer-packages = "בחירת חבילות"
installer-summary = "סיכום התקנה"
installer-confirm = "אשר התקנה"
installer-installing = "מתקין..."
installer-complete = "ההתקנה הושלמה"
installer-reboot = "אתחל עכשיו"
installer-cancel = "ביטול"
installer-back = "אחורה"
installer-next = "הבא"
installer-finish = "סיום"
installer-error = "שגיאה"
installer-warning = "אזהרה"
installer-info = "מידע"
installer-yes = "כן"
installer-no = "לא"
installer-ok = "אישור"
installer-retry = "נסה שוב"
installer-skip = "דלג"
"#.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_language_codes() {
        assert_eq!(Language::En.code(), "en");
        assert_eq!(Language::Es.code(), "es");
        assert_eq!(Language::from_code("fr"), Some(Language::Fr));
        assert_eq!(Language::from_code("invalid"), None);
    }

    #[test]
    fn test_language_names() {
        assert_eq!(Language::En.name(), "English");
        assert_eq!(Language::Ja.name(), "日本語");
        assert_eq!(Language::Ar.name(), "العربية");
    }
}