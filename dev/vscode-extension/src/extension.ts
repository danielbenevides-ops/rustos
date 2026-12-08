import * as vscode from 'vscode';
import { LanguageClient, LanguageClientOptions, ServerOptions, TransportKind } from 'vscode-languageclient/node';
import * as path from 'path';
import * as fs from 'fs';

let client: LanguageClient;

export function activate(context: vscode.ExtensionContext) {
    console.log('rustOS Developer Tools activated');

    // Register commands
    context.subscriptions.push(
        vscode.commands.registerCommand('rustos.createPackage', createXbpsPackage),
        vscode.commands.registerCommand('rustos.buildPackage', buildXbpsPackage),
        vscode.commands.registerCommand('rustos.deployPackage', deployXbpsPackage),
        vscode.commands.registerCommand('rustos.restartService', restartRunitService),
        vscode.commands.registerCommand('rustos.reloadNiri', reloadNiriConfig),
        vscode.commands.registerCommand('rustos.reloadWaybar', reloadWaybarConfig),
        vscode.commands.registerCommand('rustos.openPackageTemplate', openPackageTemplate)
    );

    // Register views
    const packagesProvider = new XbpsPackagesProvider();
    const servicesProvider = new RunitServicesProvider();
    const niriProvider = new NiriLayoutsProvider();
    const waybarProvider = new WaybarModulesProvider();

    context.subscriptions.push(
        vscode.window.registerTreeDataProvider('rustos.packages', packagesProvider),
        vscode.window.registerTreeDataProvider('rustos.services', servicesProvider),
        vscode.window.registerTreeDataProvider('rustos.niri', niriProvider),
        vscode.window.registerTreeDataProvider('rustos.waybar', waybarProvider)
    );

    // Start language server for xbps templates
    startLanguageServer(context);

    // Watch for configuration changes
    context.subscriptions.push(
        vscode.workspace.onDidChangeConfiguration(e => {
            if (e.affectsConfiguration('rustos')) {
                vscode.window.showInformationMessage('rustOS configuration changed, reloading...');
                reloadConfiguration();
            }
        })
    );

    // Register debug adapter
    context.subscriptions.push(
        vscode.debug.registerDebugAdapterDescriptorFactory('rustos-lldb', {
            createDebugAdapterDescriptor(session: vscode.DebugSession) {
                return new vscode.DebugAdapterNamedPipeServer('rustos-lldb');
            }
        })
    );

    // Set context for views
    updateViewContext();
}

function startLanguageServer(context: vscode.ExtensionContext) {
    const serverModule = context.asAbsolutePath(path.join('out', 'language-server', 'server.js'));
    const debugOptions = { execArgv: ['--nolazy', '--inspect=6009'] };

    const serverOptions: ServerOptions = {
        run: { module: serverModule, transport: TransportKind.ipc },
        debug: { module: serverModule, transport: TransportKind.ipc, options: debugOptions }
    };

    const clientOptions: LanguageClientOptions = {
        documentSelector: [{ scheme: 'file', language: 'xbps-template' }],
        synchronize: {
            fileEvents: vscode.workspace.createFileSystemWatcher('**/*.template')
        }
    };

    client = new LanguageClient(
        'xbps-template',
        'XBPS Template Language Server',
        serverOptions,
        clientOptions
    );

    client.start();
}

async function createXbpsPackage() {
    const template = await vscode.window.showQuickPick([
        { label: 'Rust Binary', detail: 'Cargo-based Rust application', template: 'rust-binary' },
        { label: 'Rust Library', detail: 'Cargo-based Rust library', template: 'rust-library' },
        { label: 'C Program', detail: 'Meson-based C application', template: 'c-program' },
        { label: 'C Library', detail: 'Meson-based C library', template: 'c-library' },
        { label: 'Python Package', detail: 'Python package with setup.py', template: 'python-package' },
        { label: 'Go Binary', detail: 'Go application', template: 'go-binary' },
        { label: 'Custom', detail: 'Empty template with all fields', template: 'custom' }
    ], { placeHolder: 'Select package template type' });

    if (!template) return;

    const name = await vscode.window.showInputBox({
        prompt: 'Enter package name',
        placeHolder: 'my-package',
        validateInput: value => /^[a-z0-9-]+$/.test(value) ? null : 'Package name must be lowercase alphanumeric with hyphens'
    });

    if (!name) return;

    const version = await vscode.window.showInputBox({
        prompt: 'Enter package version',
        placeHolder: '1.0.0',
        value: '1.0.0'
    });

    if (!version) return;

    const templateDir = vscode.workspace.getConfiguration('rustos').get<string>('packageTemplateDir') || 'templates/xbps';
    const templatePath = path.join(vscode.workspace.workspaceFolders?.[0]?.uri.fsPath || '', templateDir, `${template.template}.template`);

    let templateContent: string;
    try {
        templateContent = fs.readFileSync(templatePath, 'utf-8');
    } catch {
        templateContent = getDefaultTemplate(template.template, name, version);
    }

    const outputPath = path.join(vscode.workspace.workspaceFolders?.[0]?.uri.fsPath || '', 'xbps', `${name}.template`);
    fs.mkdirSync(path.dirname(outputPath), { recursive: true });
    fs.writeFileSync(outputPath, templateContent
        .replace(/{{name}}/g, name)
        .replace(/{{version}}/g, version)
        .replace(/{{date}}/g, new Date().toISOString().split('T')[0])
    );

    const doc = await vscode.workspace.openTextDocument(outputPath);
    await vscode.window.showTextDocument(doc);
    vscode.window.showInformationMessage(`Created XBPS package template: ${name}`);
}

async function buildXbpsPackage() {
    const editor = vscode.window.activeTextEditor;
    if (!editor || editor.document.languageId !== 'xbps-template') {
        vscode.window.showErrorMessage('Open an XBPS template file to build');
        return;
    }

    const xbpsPath = vscode.workspace.getConfiguration('rustos').get<string>('xbpsPath') || 'xbps';
    const templateFile = editor.document.fileName;

    const terminal = vscode.window.createTerminal(`Build: ${path.basename(templateFile)}`);
    terminal.show();
    terminal.sendText(`${xbpsPath} build ${templateFile}`);
}

async function deployXbpsPackage() {
    const editor = vscode.window.activeTextEditor;
    if (!editor || editor.document.languageId !== 'xbps-template') {
        vscode.window.showErrorMessage('Open an XBPS template file to deploy');
        return;
    }

    const xbpsPath = vscode.workspace.getConfiguration('rustos').get<string>('xbpsPath') || 'xbps';
    const templateFile = editor.document.fileName;

    const target = await vscode.window.showQuickPick([
        { label: 'Local', detail: 'Install to local system' },
        { label: 'Remote (SSH)', detail: 'Deploy to remote host' },
        { label: 'Container', detail: 'Deploy to container' }
    ], { placeHolder: 'Select deployment target' });

    if (!target) return;

    const terminal = vscode.window.createTerminal(`Deploy: ${path.basename(templateFile)}`);
    terminal.show();

    switch (target.label) {
        case 'Local':
            terminal.sendText(`${xbpsPath} install ${templateFile}`);
            break;
        case 'Remote (SSH)':
            const host = await vscode.window.showInputBox({ prompt: 'SSH host (user@host)' });
            if (host) terminal.sendText(`${xbpsPath} deploy ${templateFile} ${host}`);
            break;
        case 'Container':
            terminal.sendText(`${xbpsPath} container-build ${templateFile}`);
            break;
    }
}

async function restartRunitService() {
    const runitPath = vscode.workspace.getConfiguration('rustos').get<string>('runitPath') || 'runit';
    const services = await getRunitServices();

    const service = await vscode.window.showQuickPick(services, { placeHolder: 'Select service to restart' });
    if (!service) return;

    const terminal = vscode.window.createTerminal(`Restart: ${service}`);
    terminal.show();
    terminal.sendText(`${runitPath} restart ${service}`);
}

async function reloadNiriConfig() {
    const terminal = vscode.window.createTerminal('Reload Niri');
    terminal.show();
    terminal.sendText('niri msg action reload-config');
    vscode.window.showInformationMessage('Niri configuration reloaded');
}

async function reloadWaybarConfig() {
    const terminal = vscode.window.createTerminal('Reload Waybar');
    terminal.show();
    terminal.sendText('pkill -SIGUSR2 waybar');
    vscode.window.showInformationMessage('Waybar configuration reloaded');
}

async function openPackageTemplate() {
    const templateDir = vscode.workspace.getConfiguration('rustos').get<string>('packageTemplateDir') || 'templates/xbps';
    const fullPath = path.join(vscode.workspace.workspaceFolders?.[0]?.uri.fsPath || '', templateDir);

    if (!fs.existsSync(fullPath)) {
        vscode.window.showErrorMessage(`Template directory not found: ${fullPath}`);
        return;
    }

    const files = fs.readdirSync(fullPath).filter(f => f.endsWith('.template'));
    const file = await vscode.window.showQuickPick(files, { placeHolder: 'Select template to open' });
    if (!file) return;

    const doc = await vscode.workspace.openTextDocument(path.join(fullPath, file));
    await vscode.window.showTextDocument(doc);
}

function getDefaultTemplate(type: string, name: string, version: string): string {
    const templates: Record<string, string> = {
        'rust-binary': `# XBPS Template for Rust Binary: {{name}}
pkgname={{name}}
version={{version}}
revision=1
archs="x86_64 aarch64"
build_style="cargo"
configure_args=""
make_build_args=""
make_install_args=""
hostmakedepends="pkgconf"
makedepends="openssl-devel"
depends="glibc"
short_desc="Rust binary package"
maintainer="rustOS Team <team@rustos.org>"
license="MIT OR Apache-2.0"
homepage="https://github.com/rustos/{{name}}"
distfiles="https://github.com/rustos/{{name}}/archive/refs/tags/v{{version}}.tar.gz"
checksum="sha256:SKIP"
`,
        'rust-library': `# XBPS Template for Rust Library: {{name}}
pkgname={{name}}
version={{version}}
revision=1
archs="x86_64 aarch64"
build_style="cargo"
configure_args=""
make_build_args="--lib"
make_install_args=""
hostmakedepends="pkgconf"
makedepends="openssl-devel"
depends="glibc"
short_desc="Rust library package"
maintainer="rustOS Team <team@rustos.org>"
license="MIT OR Apache-2.0"
homepage="https://github.com/rustos/{{name}}"
distfiles="https://github.com/rustos/{{name}}/archive/refs/tags/v{{version}}.tar.gz"
checksum="sha256:SKIP"
`,
        'c-program': `# XBPS Template for C Program: {{name}}
pkgname={{name}}
version={{version}}
revision=1
archs="x86_64 aarch64"
build_style="meson"
configure_args="-Ddefault_library=both"
make_build_args=""
make_install_args=""
hostmakedepends="pkgconf meson"
makedepends="glibc-devel"
depends="glibc"
short_desc="C program package"
maintainer="rustOS Team <team@rustos.org>"
license="MIT"
homepage="https://github.com/rustos/{{name}}"
distfiles="https://github.com/rustos/{{name}}/archive/refs/tags/v{{version}}.tar.gz"
checksum="sha256:SKIP"
`,
        'c-library': `# XBPS Template for C Library: {{name}}
pkgname={{name}}
version={{version}}
revision=1
archs="x86_64 aarch64"
build_style="meson"
configure_args="-Ddefault_library=both"
make_build_args=""
make_install_args=""
hostmakedepends="pkgconf meson"
makedepends="glibc-devel"
depends="glibc"
short_desc="C library package"
maintainer="rustOS Team <team@rustos.org>"
license="MIT"
homepage="https://github.com/rustos/{{name}}"
distfiles="https://github.com/rustos/{{name}}/archive/refs/tags/v{{version}}.tar.gz"
checksum="sha256:SKIP"
`,
        'python-package': `# XBPS Template for Python Package: {{name}}
pkgname=python3-{{name}}
version={{version}}
revision=1
archs="x86_64 aarch64"
build_style="python"
configure_args=""
make_build_args=""
make_install_args=""
hostmakedepends="python3-setuptools python3-wheel"
makedepends=""
depends="python3"
short_desc="Python package"
maintainer="rustOS Team <team@rustos.org>"
license="MIT"
homepage="https://github.com/rustos/{{name}}"
distfiles="https://files.pythonhosted.org/packages/source/{{name:0:1}}/{{name}}/{{name}}-{{version}}.tar.gz"
checksum="sha256:SKIP"
`,
        'go-binary': `# XBPS Template for Go Binary: {{name}}
pkgname={{name}}
version={{version}}
revision=1
archs="x86_64 aarch64"
build_style="go"
configure_args=""
make_build_args=""
make_install_args=""
hostmakedepends="go"
makedepends=""
depends="glibc"
short_desc="Go binary package"
maintainer="rustOS Team <team@rustos.org>"
license="MIT"
homepage="https://github.com/rustos/{{name}}"
distfiles="https://github.com/rustos/{{name}}/archive/refs/tags/v{{version}}.tar.gz"
checksum="sha256:SKIP"
`,
        'custom': `# XBPS Template: {{name}}
pkgname={{name}}
version={{version}}
revision=1
archs="x86_64 aarch64"
build_style=""
configure_args=""
make_build_args=""
make_install_args=""
hostmakedepends=""
makedepends=""
depends=""
short_desc="{{name}} package"
maintainer="rustOS Team <team@rustos.org>"
license="MIT"
homepage="https://github.com/rustos/{{name}}"
distfiles=""
checksum="sha256:SKIP"
`
    };

    return templates[type] || templates['custom'];
}

async function getRunitServices(): Promise<string[]> {
    const runitPath = vscode.workspace.getConfiguration('rustos').get<string>('runitPath') || 'runit';
    // In a real implementation, this would query runit for available services
    return ['dhcpcd', 'sshd', 'nginx', 'docker', 'custom-service'];
}

function updateViewContext() {
    vscode.commands.executeCommand('setContext', 'rustos.hasPackages', true);
    vscode.commands.executeCommand('setContext', 'rustos.hasServices', true);
    vscode.commands.executeCommand('setContext', 'rustos.hasNiriConfig', true);
    vscode.commands.executeCommand('setContext', 'rustos.hasWaybarConfig', true);
}

function reloadConfiguration() {
    updateViewContext();
}

export function deactivate() {
    if (client) {
        client.stop();
    }
}