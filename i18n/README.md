# rustOS Internationalization (i18n)

Complete internationalization support for rustOS, providing:

- **gettext integration** - PO/MO file management and compilation
- **Rust i18n crate** - Fluent and Gettext backends with ICU support
- **Translation management** - Weblate and Crowdin synchronization
- **Font configuration** - Noto, DejaVu, Liberation with full Unicode coverage
- **Input methods** - fcitx5, IBus, fcitx5-rime for CJK and complex scripts
- **Locale generation** - glibc localedef for 100+ locales
- **Timezone database** - tzdata with automatic detection and NTP
- **Keyboard layouts** - XKB and console-setup for 100+ layouts
- **RTL language support** - Arabic, Hebrew, Persian, Urdu
- **Translation QA** - msgfmt validation, format string checks
- **mkiso overlay deployment** - All configs deployable via mkiso

## Directory Structure

```
i18n/
├── Cargo.toml                 # Rust workspace
├── build.sh                   # Unified build script
├── README.md                  # This file
├── rust-i18n/                 # Rust i18n crate (Fluent + Gettext)
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs             # Main I18nContext
│       ├── types.rs           # LanguageId, Locale, TranslationKey, PluralCategory
│       ├── error.rs           # Error types
│       ├── locale_manager.rs  # Language negotiation, RTL detection
│       ├── translation_loader.rs # Load .ftl, .po, .mo, .json
│       ├── fluent_backend.rs  # Fluent localization backend
│       └── gettext_backend.rs # Gettext localization backend
├── gettext/                   # Gettext PO/MO management
│   ├── config.toml            # Configuration
│   ├── build.sh               # Build script (extract, compile, install)
│   └── rustos.pot             # Translation template
├── fonts/                     # Font configuration
│   ├── fontconfig.toml        # Font families, substitutions, per-language
│   └── install.sh             # Install Noto, DejaVu, Liberation
├── input-methods/             # Input method frameworks
│   ├── input-methods.toml     # fcitx5, IBus, Rime configuration
│   └── install.sh             # Install and configure
├── locale/                    # Locale generation
│   ├── locale-gen.toml        # 100+ locales configuration
│   └── generate.sh            # Generate with localedef
├── timezone/                  # Timezone database
│   ├── timezone.toml          # Timezone configuration
│   └── setup.sh               # Setup tzdata and NTP
├── keyboard/                  # Keyboard layouts
│   ├── keyboard.toml          # 100+ layouts with variants
│   └── install.sh             # Configure XKB and console-setup
└── translation-management/    # Translation platform sync
    ├── weblate.yml            # Weblate Docker Compose
    ├── crowdin.yml            # Crowdin configuration
    └── sync.sh                # Sync script
```

## Quick Start

### Build Everything

```bash
cd i18n
./build.sh all
```

### Build Individual Components

```bash
# Rust i18n crate
./build.sh rust

# Gettext translations
./build.sh gettext

# Fonts
./build.sh fonts

# Input methods
./build.sh input-methods

# Locales
./build.sh locale

# Timezone
./build.sh timezone

# Keyboard
./build.sh keyboard

# Sync translations
./build.sh sync

# Create mkiso overlay
./build.sh overlay

# Verify installation
./build.sh verify
```

## Rust i18n Crate Usage

Add to your `Cargo.toml`:

```toml
[dependencies]
rustos-i18n = { path = "../i18n/rust-i18n", features = ["fluent", "gettext", "system"] }
```

### Basic Usage

```rust
use rustos_i18n::{I18nContext, I18nConfig, LanguageId, TranslationKey, t};

// Create context with defaults
let i18n = I18nContext::new()?;

// Or with custom config
let config = I18nConfig {
    default_language: "en-US".parse()?,
    supported_languages: vec!["en-US".parse()?, "ar-SA".parse()?, "zh-CN".parse()?],
    rtl_support: true,
    plural_rules: true,
    ..Default::default()
};
let i18n = I18nContext::with_config(config)?;

// Translate
let msg = i18n.translate(&t!("welcome"), &[]);

// With arguments
let msg = i18n.translate(&t!("greeting", ("name", "User")), &[]);

// Plural
let msg = i18n.translate_plural(&t!("package"), &t!("packages"), count, &[]);

// Set language
i18n.set_language("ar-SA".parse()?)?;

// Check RTL
if i18n.is_rtl("ar-SA".parse()?) {
    // Apply RTL layout
}

// Negotiate from user preferences
let lang = i18n.negotiate_language(&["fr-FR".parse()?, "de-DE".parse()?]);
```

### Using in Templates (Fluent)

```ftl
# messages.ftl
welcome = Welcome to { $os }!
greeting = Hello, { $name }!
package = Installing { $count } package
packages = Installing { $count } packages
```

## Gettext Integration

### Extract Strings

```bash
cd i18n/gettext
./build.sh extract
```

### Update PO Files

```bash
./build.sh update
```

### Compile to MO

```bash
./build.sh compile
```

### Install System-wide

```bash
sudo ./build.sh install
```

## Font Configuration

### Install Fonts

```bash
cd i18n/fonts
sudo ./install.sh install
```

### Configure Fontconfig Only

```bash
sudo ./install.sh configure
```

### Verify Installation

```bash
./install.sh verify
```

### Create mkiso Overlay

```bash
./install.sh overlay
```

## Input Methods

### Install and Configure

```bash
cd i18n/input-methods
sudo ./install.sh all
```

### Configure Only

```bash
sudo ./install.sh configure
```

### For Specific Language

```bash
# Chinese
./install.sh language zh_CN

# Japanese
./install.sh language ja

# Arabic
./install.sh language ar
```

## Locale Generation

### Generate All Locales

```bash
cd i18n/locale
sudo ./generate.sh all
```

### Generate with Custom Language

```bash
sudo ./generate.sh config en_US.UTF-8
```

### Create mkiso Overlay

```bash
./generate.sh overlay
```

## Timezone Setup

### Full Setup

```bash
cd i18n/timezone
sudo ./setup.sh all
```

### Set Specific Timezone

```bash
sudo ./setup.sh set America/New_York
```

### Auto-detect

```bash
sudo ./setup.sh detect
```

### Configure NTP

```bash
sudo ./setup.sh ntp
```

## Keyboard Configuration

### Install and Configure

```bash
cd i18n/keyboard
sudo ./install.sh all
```

### Configure for Language

```bash
sudo ./install.sh language ar_SA
```

### Create mkiso Overlay

```bash
./install.sh overlay
```

## Translation Management

### Sync with Weblate

```bash
cd i18n/translation-management
export WEBLATE_URL="https://translate.rust-os.org"
export WEBLATE_TOKEN="your-token"
./sync.sh weblate
```

### Sync with Crowdin

```bash
export CROWDIN_API_TOKEN="your-token"
./sync.sh crowdin
```

### Full Sync

```bash
./sync.sh all
```

### Generate Statistics

```bash
./sync.sh stats
```

## mkiso Integration

All components generate overlay directories that can be used with mkiso:

```toml
# In mkiso.toml
[profiles.base.overlays]
# Fonts
[[profiles.base.overlays]]
source = "i18n/mkiso-overlay"
destination = "/"
preserve_permissions = true
preserve_ownership = true
```

Or manually:

```bash
# Build overlay
./build.sh overlay

# Apply to target
cp -r i18n/mkiso-overlay/* /mnt/target/
```

## Supported Languages

### RTL Languages (Full Support)
- Arabic (ar) - Saudi Arabia, UAE, Egypt, etc.
- Hebrew (he) - Israel
- Persian (fa) - Iran
- Urdu (ur) - Pakistan

### CJK Languages
- Chinese Simplified (zh_CN)
- Chinese Traditional (zh_TW, zh_HK)
- Japanese (ja)
- Korean (ko)

### European Languages
- English (en_US, en_GB, en_CA, en_AU, etc.)
- German (de_DE, de_AT, de_CH)
- French (fr_FR, fr_CA, fr_BE, fr_CH)
- Spanish (es_ES, es_MX, es_AR, etc.)
- Italian (it_IT, it_CH)
- Portuguese (pt_PT, pt_BR)
- Russian (ru_RU, ru_UA)
- Polish (pl_PL)
- Czech (cs_CZ)
- Dutch (nl_NL, nl_BE)
- Swedish (sv_SE)
- Danish (da_DK)
- Norwegian (nb_NO, nn_NO)
- Finnish (fi_FI)
- Greek (el_GR)
- Turkish (tr_TR)
- Hungarian (hu_HU)
- Romanian (ro_RO)
- Bulgarian (bg_BG)
- Croatian (hr_HR)
- Serbian (sr_RS)
- Slovenian (sl_SI)
- Slovak (sk_SK)
- Lithuanian (lt_LT)
- Latvian (lv_LV)
- Estonian (et_EE)
- Ukrainian (uk_UA)

### Other Languages
- Hindi (hi_IN)
- Thai (th_TH)
- Vietnamese (vi_VN)
- Indonesian (id_ID)
- Georgian (ka_GE)
- Armenian (hy_AM)
- Kurdish (ku_IQ)

## Font Coverage

### Noto Fonts (Primary)
- Noto Sans / Serif / Sans Mono (Latin, Cyrillic, Greek)
- Noto Sans CJK SC / TC / JP / KR
- Noto Sans Arabic / Hebrew / Devanagari / Thai
- Noto Sans Armenian / Georgian / Bengali / Gujarati / Gurmukhi / Kannada / Malayalam / Odia / Tamil / Telugu / Sinhala
- Noto Color Emoji

### DejaVu Fonts (Fallback)
- DejaVu Sans / Serif / Sans Mono
- Full Latin, Cyrillic, Greek, IPA coverage

### Liberation Fonts (Compatibility)
- Liberation Sans / Serif / Mono
- Metrically compatible with Arial, Times New Roman, Courier New

## Keyboard Layouts

100+ layouts with variants:
- US, US-International, UK, Dvorak, Colemak, Workman
- German, French (AZERTY, BÉPO), Spanish, Italian, Portuguese
- Russian (phonetic, typewriter, DOS), Ukrainian
- Arabic (AZERTY, QWERTY, Buckwalter)
- Hebrew (standard, phonetic, biblical)
- Chinese (Pinyin, Zhuyin, Cangjie, Wubi)
- Japanese (Kana, OADG109A, NICOLA)
- Korean (Dubeolsik, Sebeolsik)
- Indian scripts (Devanagari, Bengali, Gujarati, Gurmukhi, etc.)
- Thai (TIS-820, Pattajoti)
- Vietnamese (Telex, VNI, VIQR)

## Environment Variables

### Input Methods
```bash
export GTK_IM_MODULE=fcitx
export QT_IM_MODULE=fcitx
export XMODIFIERS=@im=fcitx
export SDL_IM_MODULE=fcitx
export GLFW_IM_MODULE=fcitx
```

### Locale
```bash
export LANG=en_US.UTF-8
export LC_ALL=
```

### Timezone
```bash
export TZ=America/New_York
```

## Development

### Adding New Translations

1. Extract strings: `./build.sh gettext` (or `./build.sh extract`)
2. Initialize PO: `msginit --locale=xx_YY --input=rustos.pot --output-file=po/rustos.xx_YY.po`
3. Translate PO file
4. Compile: `./build.sh compile`
5. Validate: `./build.sh verify`

### Adding New Language to Rust Crate

1. Add to `supported_languages` in `I18nConfig::default()`
2. Add display/native names in `locale_manager.rs::get_language_names()`
3. Add plural rules in `types.rs::PluralCategory::for_language()`
4. Add RTL detection in `types.rs::TextDirection::for_language()`
5. Add scripts/territories in `locale_manager.rs`
6. Add font preferences in `fonts/fontconfig.toml`
7. Add keyboard layout in `keyboard/keyboard.toml`
8. Add input method config in `input-methods/input-methods.toml`

### Testing

```bash
# Run Rust tests
cd rust-i18n && cargo test

# Test translations
cd gettext && ./build.sh validate

# Test locale generation
cd locale && ./generate.sh validate

# Verify all
./build.sh verify
```

## Deployment

### Production Build

```bash
# Build release
cd rust-i18n && cargo build --release

# Create overlay
./build.sh overlay

# Deploy
rsync -av i18n/mkiso-overlay/ /target/root/
```

### Container Deployment

```dockerfile
# Fonts
COPY i18n/fonts/install.sh /tmp/
RUN /tmp/install.sh install

# Input methods
COPY i18n/input-methods/install.sh /tmp/
RUN /tmp/install.sh install

# Locales
COPY i18n/locale/generate.sh /tmp/
RUN /tmp/install.sh all

# Timezone
COPY i18n/timezone/setup.sh /tmp/
RUN /tmp/setup.sh all

# Keyboard
COPY i18n/keyboard/install.sh /tmp/
RUN /tmp/install.sh all

# Rust i18n crate
COPY i18n/rust-i18n /tmp/rust-i18n
RUN cd /tmp/rust-i18n && cargo build --release
```

## License

MIT OR Apache-2.0