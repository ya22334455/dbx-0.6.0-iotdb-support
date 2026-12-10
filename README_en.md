# DBX-X

Unofficial ops-oriented desktop client based on [t8y2/dbx](https://github.com/t8y2/dbx) (Apache-2.0).  
SQL IDE foundation plus message middleware, IoTDB, SSH/SFTP, config centers, object storage, and field-ops tools.

**This project:** [Feature notes (ZH)](docs/功能设计.md) · [Changelog](CHANGELOG.md) · [Release (ZH)](docs/发版.md) · [中文 README](README.md)  
**Upstream:** [t8y2/dbx](https://github.com/t8y2/dbx)  
**Downloads:** [Releases](https://github.com/cure1991/dbx-x/releases)

> Not affiliated with upstream authors or dbxio. Use this repository’s Releases only.

## Features (this fork)

### Message middleware

Dedicated UI + drivers (not fake SQL tables):

| | Capabilities |
|--|--|
| **Kafka** | Consumer-group lag (+ Markdown copy), offset reset, message replay, consume preview, produce (key/payload/headers), topic/broker configs, cluster health, ACL, topic CRUD |
| **MQTT** | Multi-topic subscribe, auto receive, burst publish, broker status, retained clear, LWT connection params, topic favorites |
| **RabbitMQ** | Queues/exchanges, peek, publish, bind, purge, CRUD, **message move** (preview then copy; optional delete source) |
| **ActiveMQ** | Queues/topics, browse/live, publish, purge, CRUD, **message move** |
| **RocketMQ** | Topics, time-window preview, publish (tag/key), CRUD |
| **NATS** | JetStream streams, browse/live, publish, create/delete/purge |
| **Pulsar** | Topics, earliest/latest/custom preview, publish with properties, CRUD |

Dangerous writes use production write protection.

### IoTDB

DB → device → timeseries browser; preview with paging; create (aligned) timeseries; insert record; TTL; delete; CSV import/export; `iotdb://` URL handling.

### SSH / SFTP

Multi-tab terminal; parameterized command library (system/network/systemd/Docker/firewall/…); per-connection favorites import/export; local forwards + probe; full SFTP (virtualized lists, search, transfer progress, edit, favorites); SFTP→terminal (`cd`/`tail -f`/…); Docker panel inside SSH (gated).

### Config / storage / observability

**Nacos** format/copy/namespace clone/history diff/rollback/import-export/services · **ZooKeeper** watch + subtree IO · **etcd** tree R/W · **S3/MinIO/RustFS** browse/presign/upload · **ES** health/ILM/templates · **Prometheus** PromQL + targets.

### Redis

Key tree/SCAN; command safety tiers; key copy; SLOWLOG; CLIENT LIST; cluster overview.

### Tools

Text toolbox (format/encode/JWT/hash/timestamps, pin + auto-detect) · per-connection network diagnose (TCP/HTTP, SSH hop).

### Safety

Sidebar categories · env labels · session-scoped production write lock · real backend errors only.

Base SQL/AI/grid features: see **[upstream DBX](https://github.com/t8y2/dbx)**.  
Details (ZH): [docs/功能设计.md](docs/功能设计.md)

## Install

[Releases](https://github.com/cure1991/dbx-x/releases) · Windows: extract · macOS unsigned: right-click Open.  
Maintainer builds: [docs/发版.md](docs/发版.md)

## Development

```bash
pnpm install
pnpm dev:tauri
```

## License

[Apache-2.0](LICENSE) · derivative of [t8y2/dbx](https://github.com/t8y2/dbx) · unofficial.

## Acknowledgements

Thanks to [t8y2/dbx](https://github.com/t8y2/dbx).
