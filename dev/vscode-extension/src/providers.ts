import * as vscode from 'vscode';
import * as path from 'path';
import * as fs from 'fs';

export class XbpsPackagesProvider implements vscode.TreeDataProvider<XbpsPackageItem> {
    private _onDidChangeTreeData: vscode.EventEmitter<XbpsPackageItem | undefined | null | void> = new vscode.EventEmitter<XbpsPackageItem | undefined | null | void>();
    readonly onDidChangeTreeData: vscode.Event<XbpsPackageItem | undefined | null | void> = this._onDidChangeTreeData.event;

    refresh(): void {
        this._onDidChangeTreeData.fire();
    }

    getTreeItem(element: XbpsPackageItem): vscode.TreeItem {
        return element;
    }

    async getChildren(element?: XbpsPackageItem): Promise<XbpsPackageItem[]> {
        if (!vscode.workspace.workspaceFolders) return [];

        const templateDir = vscode.workspace.getConfiguration('rustos').get<string>('packageTemplateDir') || 'templates/xbps';
        const fullPath = path.join(vscode.workspace.workspaceFolders[0].uri.fsPath, templateDir);

        if (!fs.existsSync(fullPath)) {
            return [new XbpsPackageItem('No templates directory found', vscode.TreeItemCollapsibleState.None, 'error')];
        }

        const files = fs.readdirSync(fullPath).filter(f => f.endsWith('.template'));
        return files.map(f => new XbpsPackageItem(f, vscode.TreeItemCollapsibleState.None, 'package', path.join(fullPath, f)));
    }
}

export class RunitServicesProvider implements vscode.TreeDataProvider<RunitServiceItem> {
    private _onDidChangeTreeData: vscode.EventEmitter<RunitServiceItem | undefined | null | void> = new vscode.EventEmitter<RunitServiceItem | undefined | null | void>();
    readonly onDidChangeTreeData: vscode.Event<RunitServiceItem | undefined | null | void> = this._onDidChangeTreeData.event;

    refresh(): void {
        this._onDidChangeTreeData.fire();
    }

    getTreeItem(element: RunitServiceItem): vscode.TreeItem {
        return element;
    }

    async getChildren(element?: RunitServiceItem): Promise<RunitServiceItem[]> {
        if (element) return [];

        const services = [
            { name: 'dhcpcd', status: 'running', description: 'DHCP client daemon' },
            { name: 'sshd', status: 'running', description: 'SSH daemon' },
            { name: 'nginx', status: 'stopped', description: 'Web server' },
            { name: 'docker', status: 'running', description: 'Container engine' },
            { name: 'waybar', status: 'running', description: 'Status bar' },
            { name: 'niri', status: 'running', description: 'Wayland compositor' }
        ];

        return services.map(s => new RunitServiceItem(s.name, s.status, s.description));
    }
}

export class NiriLayoutsProvider implements vscode.TreeDataProvider<NiriLayoutItem> {
    private _onDidChangeTreeData: vscode.EventEmitter<NiriLayoutItem | undefined | null | void> = new vscode.EventEmitter<NiriLayoutItem | undefined | null | void>();
    readonly onDidChangeTreeData: vscode.Event<NiriLayoutItem | undefined | null | void> = this._onDidChangeTreeData.event;

    refresh(): void {
        this._onDidChangeTreeData.fire();
    }

    getTreeItem(element: NiriLayoutItem): vscode.TreeItem {
        return element;
    }

    async getChildren(element?: NiriLayoutItem): Promise<NiriLayoutItem[]> {
        if (!vscode.workspace.workspaceFolders) return [];

        const configPath = vscode.workspace.getConfiguration('rustos').get<string>('niriConfigPath') || '${workspaceFolder}/.config/niri';
        const fullPath = configPath.replace('${workspaceFolder}', vscode.workspace.workspaceFolders[0].uri.fsPath);

        if (!fs.existsSync(fullPath)) {
            return [new NiriLayoutItem('No niri config found', vscode.TreeItemCollapsibleState.None, 'error')];
        }

        const items: NiriLayoutItem[] = [];

        // Check for kdl config
        const kdlPath = path.join(fullPath, 'config.kdl');
        if (fs.existsSync(kdlPath)) {
            items.push(new NiriLayoutItem('config.kdl', vscode.TreeItemCollapsibleState.Collapsed, 'config', kdlPath));
        }

        // Check for layouts directory
        const layoutsDir = path.join(fullPath, 'layouts');
        if (fs.existsSync(layoutsDir)) {
            const layouts = fs.readdirSync(layoutsDir).filter(f => f.endsWith('.kdl'));
            layouts.forEach(l => items.push(new NiriLayoutItem(l, vscode.TreeItemCollapsibleState.None, 'layout', path.join(layoutsDir, l))));
        }

        return items.length > 0 ? items : [new NiriLayoutItem('No layouts found', vscode.TreeItemCollapsibleState.None, 'info')];
    }
}

export class WaybarModulesProvider implements vscode.TreeDataProvider<WaybarModuleItem> {
    private _onDidChangeTreeData: vscode.EventEmitter<WaybarModuleItem | undefined | null | void> = new vscode.EventEmitter<WaybarModuleItem | undefined | null | void>();
    readonly onDidChangeTreeData: vscode.Event<WaybarModuleItem | undefined | null | void> = this._onDidChangeTreeData.event;

    refresh(): void {
        this._onDidChangeTreeData.fire();
    }

    getTreeItem(element: WaybarModuleItem): vscode.TreeItem {
        return element;
    }

    async getChildren(element?: WaybarModuleItem): Promise<WaybarModuleItem[]> {
        if (!vscode.workspace.workspaceFolders) return [];

        const configPath = vscode.workspace.getConfiguration('rustos').get<string>('waybarConfigPath') || '${workspaceFolder}/.config/waybar';
        const fullPath = configPath.replace('${workspaceFolder}', vscode.workspace.workspaceFolders[0].uri.fsPath);

        if (!fs.existsSync(fullPath)) {
            return [new WaybarModuleItem('No waybar config found', vscode.TreeItemCollapsibleState.None, 'error')];
        }

        const items: WaybarModuleItem[] = [];

        // Main config
        const configPathFull = path.join(fullPath, 'config.jsonc');
        if (fs.existsSync(configPathFull)) {
            items.push(new WaybarModuleItem('config.jsonc', vscode.TreeItemCollapsibleState.Collapsed, 'config', configPathFull));
        }

        // Style
        const stylePath = path.join(fullPath, 'style.css');
        if (fs.existsSync(stylePath)) {
            items.push(new WaybarModuleItem('style.css', vscode.TreeItemCollapsibleState.None, 'style', stylePath));
        }

        // Modules directory
        const modulesDir = path.join(fullPath, 'modules');
        if (fs.existsSync(modulesDir)) {
            const modules = fs.readdirSync(modulesDir).filter(f => f.endsWith('.jsonc') || f.endsWith('.js') || f.endsWith('.sh'));
            modules.forEach(m => items.push(new WaybarModuleItem(m, vscode.TreeItemCollapsibleState.None, 'module', path.join(modulesDir, m))));
        }

        return items.length > 0 ? items : [new WaybarModuleItem('No modules found', vscode.TreeItemCollapsibleState.None, 'info')];
    }
}

export class XbpsPackageItem extends vscode.TreeItem {
    constructor(
        public readonly label: string,
        public readonly collapsibleState: vscode.TreeItemCollapsibleState,
        public readonly type: 'package' | 'error' | 'info',
        public readonly filePath?: string
    ) {
        super(label, collapsibleState);
        this.tooltip = filePath;
        this.description = type;
        this.contextValue = type;

        if (type === 'package' && filePath) {
            this.command = {
                command: 'vscode.open',
                title: 'Open Package',
                arguments: [vscode.Uri.file(filePath)]
            };
            this.iconPath = new vscode.ThemeIcon('package');
        } else if (type === 'error') {
            this.iconPath = new vscode.ThemeIcon('error');
        } else {
            this.iconPath = new vscode.ThemeIcon('info');
        }
    }
}

export class RunitServiceItem extends vscode.TreeItem {
    constructor(
        public readonly name: string,
        public readonly status: 'running' | 'stopped',
        public readonly description: string
    ) {
        super(name, vscode.TreeItemCollapsibleState.None);
        this.tooltip = description;
        this.description = status;
        this.contextValue = 'service';

        this.iconPath = status === 'running'
            ? new vscode.ThemeIcon('play', new vscode.ThemeColor('charts.green'))
            : new vscode.ThemeIcon('debug-stop', new vscode.ThemeColor('charts.red'));

        this.command = {
            command: 'rustos.restartService',
            title: 'Restart Service',
            arguments: [name]
        };
    }
}

export class NiriLayoutItem extends vscode.TreeItem {
    constructor(
        public readonly label: string,
        public readonly collapsibleState: vscode.TreeItemCollapsibleState,
        public readonly type: 'config' | 'layout' | 'error' | 'info',
        public readonly filePath?: string
    ) {
        super(label, collapsibleState);
        this.tooltip = filePath;
        this.description = type;
        this.contextValue = type;

        if (filePath && (type === 'config' || type === 'layout')) {
            this.command = {
                command: 'vscode.open',
                title: 'Open Layout',
                arguments: [vscode.Uri.file(filePath)]
            };
            this.iconPath = new vscode.ThemeIcon(type === 'config' ? 'gear' : 'layout');
        } else if (type === 'error') {
            this.iconPath = new vscode.ThemeIcon('error');
        } else {
            this.iconPath = new vscode.ThemeIcon('info');
        }
    }
}

export class WaybarModuleItem extends vscode.TreeItem {
    constructor(
        public readonly label: string,
        public readonly collapsibleState: vscode.TreeItemCollapsibleState,
        public readonly type: 'config' | 'style' | 'module' | 'error' | 'info',
        public readonly filePath?: string
    ) {
        super(label, collapsibleState);
        this.tooltip = filePath;
        this.description = type;
        this.contextValue = type;

        if (filePath) {
            this.command = {
                command: 'vscode.open',
                title: 'Open Module',
                arguments: [vscode.Uri.file(filePath)]
            };
            const icons: Record<string, string> = {
                'config': 'gear',
                'style': 'paintbrush',
                'module': 'plug'
            };
            this.iconPath = new vscode.ThemeIcon(icons[type] || 'file');
        } else if (type === 'error') {
            this.iconPath = new vscode.ThemeIcon('error');
        } else {
            this.iconPath = new vscode.ThemeIcon('info');
        }
    }
}