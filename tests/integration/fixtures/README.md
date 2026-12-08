# Test Fixtures

This directory contains reference files for integration tests.

## Reference Screenshots

For desktop tests, place reference screenshots here:

- `niri.png` - Expected niri desktop appearance
- `waybar.png` - Expected waybar appearance
- `foot.png` - Expected foot terminal appearance
- `yamiwall.png` - Expected yamiwall appearance

These are used by the `compare_screenshot` function in the QEMU controller to verify visual correctness.

## Generating Reference Screenshots

1. Run the desktop tests manually on a known-good system
2. Copy the generated screenshots from the output directory to this fixtures directory
3. Rename them to match the expected names above

## Other Fixtures

Additional test fixtures can be added here as needed (test ISO images, configuration files, etc.)