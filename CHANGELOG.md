# Changelog (DBX-X)

Unofficial derivative of [t8y2/dbx](https://github.com/t8y2/dbx) (Apache-2.0).  
Builds: [Releases](https://github.com/cure1991/dbx-x/releases)

Compared against a local ~0.5.x DBX baseline vs this ~0.6.x tree (drivers/components).  
**Added** = largely absent in baseline. **Enhanced** = existed, thickened here.

---

## Unreleased / working tree

### Added
- Message middleware stack: Kafka, MQTT, RabbitMQ, RocketMQ, NATS, Pulsar, ActiveMQ
- Kafka ops: lag, replay, topic/broker config, health, ACL describe, consume/produce preview, …
- SSH/SFTP + Docker panel in SSH
- S3/MinIO/RustFS, etcd, Elasticsearch, Prometheus
- Nacos, ZooKeeper, FTP, IoTDB-oriented support
- Connection environment labels + production write gate

### Enhanced
- Redis: copy keys and richer ops on top of upstream-style browser
- Mongo / core SQL desktop: mostly inherited — not claimed as fork-original

### Docs
- README attribution + this changelog

---

## Release notes workflow
1. Tag `v*`
2. Actions build (unsigned macOS: right-click → Open)
3. Move delivered Unreleased items under a version heading

## Do not list as done
- Half-built features
- Stock upstream capabilities rebranded as exclusive
