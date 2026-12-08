# RustOS Package Repository Server

A high-performance, feature-rich package repository server for RustOS, compatible with xbps package manager. Built with Rust and Axum for maximum performance and reliability.

## Features

- **HTTP Server**: Built on Axum with TLS support, serving static files and API endpoints
- **Repository Index**: xbps-compatible repodata with zstd compression
- **Package Management**: Upload, download, delete, and search packages
- **Search API**: Full-text search with pagination (xbps-query -Rs compatible)
- **Version Comparison**: Compare package versions and dependencies
- **GPG Signing**: Cryptographic signing of repodata and packages
- **GPG Key Management**: Import, list, verify, export, and generate keys
- **Mirror Sync**: Automatic synchronization from upstream mirrors (HTTP/rsync)
- **CDN Integration**: CloudFlare cache purging and analytics
- **Health Checks**: Comprehensive health monitoring endpoint
- **Statistics**: Download tracking, popular packages, bandwidth usage
- **Rate Limiting**: Configurable request rate limiting with whitelist
- **Authentication**: Optional token/JWT/Basic auth for private repositories
- **Runit/ Systemd**: Production-ready service management
- **Docker**: Containerized deployment with docker-compose

## Quick Start

### Using Docker (Recommended)

```bash
# Build and start
docker-compose up -d

# View logs
docker-compose logs -f repo-server

# Stop
docker-compose down
```

### Manual Installation

```bash
# Build from source
make build

# Generate config
make gen-config

# Install as runit service
sudo make install-runit

# Or install as systemd service
sudo make install-systemd
```

## Configuration

The server is configured via `config.toml`. Key sections:

```toml
[server]
host = "0.0.0.0"
port = 8080
workers = 4

[repository]
root_path = "/var/lib/repo-server/packages"
index_path = "/var/lib/repo-server/repodata"
compression = "zstd"
sign_repodata = true

[gpg]
keyring_path = "/var/lib/repo-server/gpg"
signing_key = "YOUR_KEY_FINGERPRINT"

[mirror]
enabled = true
sync_interval = 3600

[cdn]
enabled = true
provider = "cloudflare"
zone_id = "YOUR_ZONE_ID"
api_token = "YOUR_API_TOKEN"

[auth]
enabled = true
type = "token"
tokens = ["your-api-token-here"]

[rate_limit]
enabled = true
requests_per_minute = 100
```

## API Endpoints

### Repository Index
- `GET /repodata/:arch/:component` - Get compressed repodata (zstd)
- `GET /repodata/:arch/:component.sig` - Get GPG signature

### Package Management
- `GET /api/v1/packages` - List all packages
- `GET /api/v1/packages/:name` - Get latest package version
- `GET /api/v1/packages/:name/:version` - Get specific package version
- `POST /api/v1/packages` - Upload package (multipart/form-data)
- `DELETE /api/v1/packages/:name/:version` - Delete package

### Search & Comparison
- `GET /api/v1/search?q=query&arch=x86_64&component=base&page=0&per_page=20`
- `GET /api/v1/compare?name=pkg&v1=1.0.0&v2=2.0.0`

### Downloads
- `GET /api/v1/download/:arch/:component/:filename` - Download package file

### GPG Keys
- `GET /api/v1/gpg/keys` - List all keys
- `POST /api/v1/gpg/keys` - Import public key
- `GET /api/v1/gpg/keys/:fingerprint` - Get key details
- `DELETE /api/v1/gpg/keys/:fingerprint?secret=false` - Delete key
- `GET /api/v1/gpg/keys/:fingerprint/export?secret=false` - Export key
- `POST /api/v1/gpg/generate` - Generate new key pair

### Mirror Sync
- `POST /api/v1/mirror/sync` - Trigger manual sync
- `GET /api/v1/mirror/status` - Get mirror status

### CDN
- `POST /api/v1/cdn/purge` - Purge cache (urls, tags, or all)

### Statistics
- `GET /api/v1/stats?days=30` - Repository statistics
- `GET /api/v1/stats/popular?days=30&limit=20` - Popular packages

### Health
- `GET /health` - Health check endpoint

## Service Management

### Runit
```bash
sv status repo-server      # Check status
sv start repo-server       # Start service
sv stop repo-server        # Stop service
sv restart repo-server     # Restart service
sv log repo-server         # View logs
```

### Systemd
```bash
systemctl status repo-server
systemctl start repo-server
systemctl stop repo-server
systemctl restart repo-server
journalctl -u repo-server -f
```

### Docker
```bash
docker-compose up -d
docker-compose logs -f repo-server
docker-compose down
```

## Directory Structure

```
/var/lib/repo-server/
├── packages/
│   ├── x86_64/
│   │   ├── base/
│   │   ├── extra/
│   │   └── community/
│   └── aarch64/
│       └── ...
├── repodata/
│   ├── x86_64/
│   │   └── base/
│   │       ├── repodata.json.zst
│   │       └── repodata.json.zst.sig
│   └── ...
└── gpg/
    ├── KEYID.pub
    ├── KEYID.sec
    └── KEYID.rev

/var/log/repo-server/
└── current (svlogd managed)

/etc/repo-server/
└── config.toml
```

## Adding Packages

### Via API
```bash
curl -X POST http://localhost:8080/api/v1/packages \
  -H "Authorization: Bearer YOUR_TOKEN" \
  -F "package=@package-1.0.0-x86_64.xbps" \
  -F "arch=x86_64" \
  -F "component=base"
```

### Manual (then reindex)
```bash
cp package-1.0.0-x86_64.xbps /var/lib/repo-server/packages/x86_64/base/
# Trigger reindex via API or restart
```

## GPG Key Management

```bash
# Import public key
curl -X POST http://localhost:8080/api/v1/gpg/keys \
  -H "Authorization: Bearer YOUR_TOKEN" \
  --data-binary @public.key

# Generate new key pair
curl -X POST http://localhost:8080/api/v1/gpg/generate \
  -H "Authorization: Bearer YOUR_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"name": "Repo Signer", "email": "repo@rustos.org", "passphrase": "secure-passphrase"}'

# List keys
curl http://localhost:8080/api/v1/gpg/keys
```

## Mirror Synchronization

Configure mirrors in `config.toml`:

```toml
[mirror]
enabled = true
sync_interval = 3600
mirrors = [
  { name = "primary", url = "https://mirror.rustos.org", priority = 1, protocol = "https" },
  { name = "backup", url = "rsync://mirror2.rustos.org", priority = 2, protocol = "rsync" }
]
```

Trigger manual sync:
```bash
curl -X POST http://localhost:8080/api/v1/mirror/sync \
  -H "Authorization: Bearer YOUR_TOKEN"
```

## CDN Integration (CloudFlare)

```toml
[cdn]
enabled = true
provider = "cloudflare"
zone_id = "your-zone-id"
api_token = "your-api-token"
purge_on_update = true
cache_ttl = 86400
```

Purge cache:
```bash
# Purge specific URLs
curl -X POST http://localhost:8080/api/v1/cdn/purge \
  -H "Authorization: Bearer YOUR_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"urls": ["https://mirror.rustos.org/packages/x86_64/base/pkg-1.0.xbps"]}'

# Purge by tags
curl -X POST http://localhost:8080/api/v1/cdn/purge \
  -d '{"tags": ["repo-packages"]}'

# Purge everything
curl -X POST http://localhost:8080/api/v1/cdn/purge \
  -d '{"all": true}'
```

## Monitoring

### Health Check
```bash
curl http://localhost:8080/health
```

Response:
```json
{
  "status": "healthy",
  "timestamp": "2024-01-15T10:30:00Z",
  "version": "0.1.0",
  "uptime_seconds": 3600,
  "checks": {
    "database": {"status": "healthy", "message": "Database connection OK", "latency_ms": 5},
    "repository": {"status": "healthy", "message": "Repository paths OK", "latency_ms": 2},
    "gpg": {"status": "healthy", "message": "GPG keys OK", "latency_ms": 10},
    "mirror": {"status": "healthy", "message": "Mirror sync enabled", "latency_ms": 1},
    "stats": {"status": "healthy", "message": "Statistics enabled", "latency_ms": 1},
    "disk": {"status": "healthy", "message": "Disk usage OK: 45%", "latency_ms": 50},
    "memory": {"status": "healthy", "message": "Memory usage OK: 60%", "latency_ms": 5}
  }
}
```

### Statistics
```bash
curl http://localhost:8080/api/v1/stats?days=7
```

### Prometheus Metrics
Available at `/metrics` when enabled.

## Security

- Rate limiting prevents abuse
- Optional authentication for write operations
- GPG signing ensures package integrity
- TLS termination via nginx recommended
- Security headers configured in nginx

## Performance Tuning

- Adjust `server.workers` based on CPU cores
- Increase `server.max_body_size` for large packages
- Tune `rate_limit` for your traffic patterns
- Enable CDN for geographic distribution
- Use SSD storage for repository data

## License

MIT License - see LICENSE file for details.

## Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Run tests and linting
5. Submit a pull request

## Support

- Issues: GitHub Issues
- Documentation: Wiki
- Community: Discord/Matrix