#!/usr/bin/env node

/**
 * Install Git hooks for rustOS projects
 */

const fs = require('fs');
const path = require('path');
const { execSync } = require('child_process');

const HOOKS_DIR = '.git/hooks';
const HOOKS_SOURCE_DIR = path.join(__dirname, 'hooks');

function ensureDir(dir) {
    if (!fs.existsSync(dir)) {
        fs.mkdirSync(dir, { recursive: true });
    }
}

function copyHook(source, dest) {
    const content = fs.readFileSync(source, 'utf-8');
    fs.writeFileSync(dest, content, { mode: 0o755 });
    console.log(`Installed hook: ${path.basename(dest)}`);
}

function installHooks() {
    if (!fs.existsSync('.git')) {
        console.error('Error: Not a git repository');
        process.exit(1);
    }

    ensureDir(HOOKS_DIR);

    const hooks = [
        'pre-commit',
        'commit-msg',
        'pre-push',
        'prepare-commit-msg'
    ];

    for (const hook of hooks) {
        const source = path.join(HOOKS_SOURCE_DIR, hook);
        const dest = path.join(HOOKS_DIR, hook);

        if (fs.existsSync(source)) {
            copyHook(source, dest);
        } else {
            console.warn(`Hook source not found: ${source}`);
        }
    }

    // Install commitlint config
    const commitlintConfig = path.join(__dirname, 'commitlint.config.js');
    if (fs.existsSync(commitlintConfig)) {
        fs.copyFileSync(commitlintConfig, 'commitlint.config.js');
        console.log('Installed commitlint.config.js');
    }

    // Install conventional commits config
    const conventionalConfig = path.join(__dirname, 'conventional-commits.config.js');
    if (fs.existsSync(conventionalConfig)) {
        fs.copyFileSync(conventionalConfig, 'conventional-commits.config.js');
        console.log('Installed conventional-commits.config.js');
    }

    // Install lint-staged config
    const lintStagedConfig = path.join(__dirname, 'lint-staged.config.js');
    if (fs.existsSync(lintStagedConfig)) {
        fs.copyFileSync(lintStagedConfig, 'lint-staged.config.js');
        console.log('Installed lint-staged.config.js');
    }

    console.log('\nGit hooks installed successfully!');
    console.log('Run "npm install" to install dependencies if needed.');
}

if (require.main === module) {
    installHooks();
}

module.exports = { installHooks };