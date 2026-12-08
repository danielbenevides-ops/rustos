# RustOS Observability Stack

A comprehensive, production-ready observability stack for RustOS, fully supervised by **runit** (no systemd).

## 🏗️ Architecture Overview

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                         RUSTOS OBSERVABILITY STACK                          │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  ┌──────────┐  ┌──────────┐  ┌──────────┐  ┌──────────┐  ┌──────────┐     │
│  │ METRICS  │  │  LOGS    │  │ TRACES   │  │PROFILING │  │ ALERTING │     │
│  ├──────────┤  ├──────────┤  ├──────────┤  ├──────────┤  ├──────────┤     │
│  │Prometheus│  │  Loki    │  │  Tempo   │  │ py-spy   │  │Alertmgr  │     │
│  │Node Exp. │  │ Promtail │  │  Jaeger  │  │  perf    │  │  Karma   │     │
│  │  cAdvisor│  │FluentBit │  │OTEL Coll │  │  pprof   │  │          │     │
│  └──────────┘  └──────────┘  └──────────┘  └──────────┘  └──────────┘     │
│        │            │            │            │            │               │
│        └────────────┴────────────┴────────────┴────────────┘               │
│                              │                                              │
│                    ┌─────────▼─────────┐                                    │
│                    │     GRAFANA       │                                    │
│                    │  (Dashboards/     │                                    │
│                    │   Visualization)  │                                    │
│                    └───────────────────┘                                    │
│                              │                                              │
│         ┌────────────────────┼────────────────────┐                         │
│         ▼                    ▼                    ▼                         │
│  ┌────────────┐      ┌────────────┐      ┌────────────┐                    │
│  │    SLO     │      │  DIST.     │      │  ANOMALY   │                    │
│  │  / SLI     │      │  TRACING   │      │ DETECTION  │                    │
│  │            │      │  (W3C)     │      │   (ML)     │                    │
│  └────────────┘      └────────────┘      └────────────┘                    │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

## 📦 Components

### 1. Metrics (Prometheus Stack)
| Component | Port | Description |
|-----------|------|-------------|
| Prometheus | 9090 | Time-series database & query engine |
| Node Exporter | 9100 | Host-level metrics (CPU, memory, disk, network) |
| cAdvisor | 8080 | Container resource usage metrics |
| Blackbox Exporter | 9115 | HTTP/TCP/ICMP/DNS probing |

### 2. Logs (Loki Stack)
| Component | Port | Description |
|-----------|------|-------------|
| Loki | 3100 | Log aggregation & query |
| Promtail | 9080 | Log shipper (systemd, Docker, files) |
| Fluent Bit | 2020 | Advanced log processing & enrichment |

### 3. Traces (Tempo/Jaeger/OTEL)
| Component | Ports | Description |
|-----------|-------|-------------|
| Tempo | 3200, 4317, 4318 | Distributed tracing backend |
| Jaeger | 16686, 14250, 6831 | Tracing UI & collector |
| OTEL Collector | 4317, 4318, 8888 | Unified telemetry pipeline |

### 4. Profiling
| Component | Port | Description |
|-----------|------|-------------|
| py-spy | 4040 | Python continuous profiling |
| perf | - | Linux kernel profiling (eBPF) |
| pprof | 6060 | Go/Rust/Python pprof endpoint |

### 5. Alerting
| Component | Port | Description |
|-----------|------|-------------|
| Alertmanager | 9093 | Alert routing & deduplication |
| Karma | 8080 | Alertmanager UI |

### 6. Dashboards
| Component | Port | Description |
|-----------|------|-------------|
| Grafana | 3000 | Visualization & dashboarding |

## 🚀 Quick Start

### Using Docker Compose (Recommended)

```bash
cd H:\rustos\observability
docker-compose up -d
```

### Using Runit Services (Production)

Each component has a runit service in `runit/<component>/run`:

```bash
# Install runit (if not present)
# On Ubuntu/Debian: apt-get install runit
# On Alpine: apk add runit

# Link services to runit service directory
ln -s /path/to/rustos/observability/runit/prometheus /etc/service/prometheus
ln -s /path/to/rustos/observability/runit/node-exporter /etc/service/node-exporter
ln -s /path/to/rustos/observability/runit/cadvisor /etc/service/cadvisor
ln -s /path/to/rustos/observability/runit/loki /etc/service/loki
ln -s /path/to/rustos/observability/runit/promtail /etc/service/promtail
ln -s /path/to/rustos/observability/runit/fluent-bit /etc/service/fluent-bit
ln -s /path/to/rustos/observability/runit/tempo /etc/service/tempo
ln -s /path/to/rustos/observability/runit/jaeger /etc/service/jaeger
ln -s /path/to/rustos/observability/runit/otel-collector /etc/service/otel-collector
ln -s /path/to/rustos/observability/runit/py-spy /etc/service/py-spy
ln -s /path/to/rustos/observability/runit/perf /etc/service/perf
ln -s /path/to/rustos/observability/runit/pprof /etc/service/pprof
ln -s /path/to/rustos/observability/runit/alertmanager /etc/service/alertmanager
ln -s /path/to/rustos/observability/runit/karma /etc/service/karma
ln -s /path/to/rustos/observability/runit/grafana /etc/service/grafana

# Services start automatically via runit
```

## 🔧 Configuration

### Environment Variables

Create a `.env` file or export these variables:

```bash
# Grafana
GRAFANA_ADMIN_PASSWORD=your_secure_password
GRAFANA_SECRET_KEY=your_secret_key

# Alertmanager
ALERTMANAGER_SMTP_USER=your_smtp_user
ALERTMANAGER_SMTP_PASSWORD=your_smtp_password
SLACK_WEBHOOK_URL=https://hooks.slack.com/services/...
PAGERDUTY_CRITICAL_KEY=your_pagerduty_key
OPSGENIE_API_KEY=your_opsgenie_key

# cAdvisor
CADVISOR_INFLUX_PASSWORD=your_influx_password

# Pyroscope (if using)
PYROSCOPE_AUTH_TOKEN=your_token
```

### Custom Metrics

Add your application metrics by:

1. **Prometheus exposition format** at `/metrics` endpoint
2. **OpenTelemetry** via OTEL Collector (port 4317/4318)
3. **StatsD** via Telegraf (add to docker-compose)
4. **Custom business metrics** in `custom-metrics/config.yml`

### Distributed Tracing (W3C TraceContext)

All services propagate `traceparent` and `tracestate` headers automatically.

```python
# Python example
from opentelemetry import trace
from opentelemetry.propagate import inject

tracer = trace.get_tracer(__name__)
with tracer.start_as_current_span("my-operation") as span:
    headers = {}
    inject(headers)
    # Pass headers to downstream services
    requests.get("http://service-b/api", headers=headers)
```

## 📊 Pre-built Dashboards

| Dashboard | UID | Description |
|-----------|-----|-------------|
| Node Overview | `node-overview` | Host-level metrics |
| Container Overview | `container-overview` | cAdvisor container metrics |
| Application Overview | `application-overview` | RED metrics (Rate, Errors, Duration) |
| Distributed Tracing | `traces-overview` | Tempo/Jaeger trace analytics |
| Logs Overview | `logs-overview` | Loki log analytics |
| SLO Dashboard | `slo-dashboard` | Error budgets & burn rates |

Access Grafana at `http://localhost:3000` (admin/admin)

## 🎯 SLO/SLI Definitions

Defined in `slo/definitions.yml` following OpenSLO spec:

- **API Availability**: 99.9% (30d rolling)
- **API Latency P95**: < 500ms (99% of requests)
- **Database Availability**: 99.99%
- **Database Latency P95**: < 100ms
- **Cache Hit Rate**: > 95%
- **Trace Ingestion**: 99.9%
- **Log Ingestion**: 99.9%
- **Alert Delivery**: 99.9%

## 🤖 Anomaly Detection

ML-based detection in `anomaly-detection/config.yml`:

- **Isolation Forest**: Multivariate anomaly detection
- **Prophet**: Seasonal/trend forecasting
- **Statistical Process Control**: Control charts
- **LSTM Autoencoder**: Deep learning (optional, requires GPU)

Detected anomalies are correlated across metrics and enriched with traces/logs.

## 🔗 Service URLs

| Service | URL |
|---------|-----|
| Grafana | http://localhost:3000 |
| Prometheus | http://localhost:9090 |
| Alertmanager | http://localhost:9093 |
| Karma | http://localhost:8080 |
| Loki | http://localhost:3100 |
| Tempo | http://localhost:3200 |
| Jaeger | http://localhost:16686 |
| OTEL Collector | http://localhost:8888 |
| Node Exporter | http://localhost:9100 |
| cAdvisor | http://localhost:8080 |
| py-spy | http://localhost:4040 |
| Blackbox | http://localhost:9115 |

## 📁 Directory Structure

```
observability/
├── docker-compose.yml          # Full stack deployment
├── README.md                   # This file
├── metrics/
│   ├── prometheus.yml          # Prometheus config
│   ├── rules/                  # Alert rules
│   ├── node-exporter/          # Node exporter config
│   ├── cadvisor/               # cAdvisor config
│   └── blackbox.yml            # Blackbox exporter config
├── logs/
│   ├── loki/                   # Loki config
│   ├── promtail/               # Promtail config
│   └── fluent-bit/             # Fluent Bit config + parsers + Lua scripts
├── traces/
│   ├── tempo/                  # Tempo config
│   ├── jaeger/                 # Jaeger config
│   └── otel-collector/         # OTEL Collector config
├── profiling/
│   ├── py-spy/                 # py-spy config
│   ├── perf/                   # perf config
│   └── pprof/                  # pprof config
├── alerting/
│   ├── alertmanager/           # Alertmanager config
│   └── karma/                  # Karma config
├── dashboards/
│   └── grafana/                # Grafana datasources + dashboards
├── slo/
│   ├── definitions.yml         # OpenSLO SLO definitions
│   └── dashboards/             # SLO Grafana dashboards
├── distributed-tracing/
│   └── w3c-tracecontext/       # W3C TraceContext config
├── custom-metrics/
│   └── config.yml              # Business/System/App metric definitions
├── anomaly-detection/
│   └── config.yml              # ML anomaly detection config
└── runit/                      # Runit service scripts
    ├── prometheus/
    ├── node-exporter/
    ├── cadvisor/
    ├── loki/
    ├── promtail/
    ├── fluent-bit/
    ├── tempo/
    ├── jaeger/
    ├── otel-collector/
    ├── py-spy/
    ├── perf/
    ├── pprof/
    ├── alertmanager/
    ├── karma/
    └── grafana/
```

## 🛡️ Security Considerations

- All services run as non-root where possible
- Authentication enabled for Grafana, Alertmanager
- TLS support configurable for all components
- Network isolation via Docker bridge network
- Secrets via environment variables or Docker secrets

## 🔍 Troubleshooting

### Check service status (runit)
```bash
sv status /etc/service/prometheus
sv status /etc/service/loki
# etc.
```

### View logs
```bash
sv log /etc/service/prometheus
journalctl -u prometheus -f  # if using systemd for runit
```

### Common Issues

1. **Prometheus OOM**: Increase `--storage.tsdb.retention.size` or add memory limits
2. **Loki ingestion rate limited**: Increase `limits_config.ingestion_rate_mb`
3. **Tempo compaction issues**: Check `compactor.compaction_window` settings
4. **OTEL Collector memory**: Adjust `memory_limiter.limit_percentage`

## 📚 References

- [Prometheus Best Practices](https://prometheus.io/docs/practices/)
- [Loki Documentation](https://grafana.com/docs/loki/)
- [Tempo Documentation](https://grafana.com/docs/tempo/)
- [OpenTelemetry Specification](https://opentelemetry.io/docs/specs/otel/)
- [W3C TraceContext](https://www.w3.org/TR/trace-context/)
- [Google SRE Workbook - SLOs](https://sre.google/workbook/table-of-contents/)
- [OpenSLO Specification](https://github.com/OpenSLO/OpenSLO)

## 📄 License

Part of RustOS project. See main repository for license.