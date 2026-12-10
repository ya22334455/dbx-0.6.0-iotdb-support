# 版本说明（DBX-X）

基于 [t8y2/dbx](https://github.com/t8y2/dbx)（Apache-2.0）的**非官方**改造版。  
安装包：[Releases](https://github.com/ya22334455/dbx-0.6.0-iotdb-support/releases)

对比说明：相对本机更接近底座的 DBX（约 0.5.x）与本仓库（约 0.6.x）做过目录/驱动差集；  
**新增** = 底座基本没有；**增强** = 底座已有、本仓库加厚。

---

## Unreleased / 当前工作区

### 新增（相对底座）

#### 消息中间件
- Kafka / MQTT / RabbitMQ / RocketMQ / NATS / Pulsar / ActiveMQ：前端面板 + `*_driver` / ops
- Kafka 运维：消费组 Lag、消息重放、Topic/Broker 配置只读、集群健康、ACL 描述、预览消费/生产等

#### SSH / 远程
- SSH 终端、SFTP 浏览及相关 UI
- SSH 内 Docker 容器面板（列表、日志、start/stop/restart）

#### 存储 / 配置 / 可观测
- S3 / MinIO / RustFS（含连接表单与 URL 解析修复）
- etcd（put/delete 走生产门禁；watch 可后续）
- Elasticsearch、Prometheus 运维向
- Nacos、ZooKeeper、FTP、IoTDB 等面板/驱动

#### 连接与安全
- 连接环境标识（自动 / 生产 / 非生产 / 未知）及侧栏展示
- 生产写操作门禁

### 增强（底座已有）
- Redis：在已有 Key 浏览器上增加复制等运维能力（ops 接口更厚）
- Mongo / 通用 SQL 桌面能力：仍以继承上游为主，不单列为「首创」

### 文档
- README.md：产品向中文主页（对照表 + 能力速览 + 安装）
- docs/功能设计.md：SSH/SFTP/MQ/IoTDB/Nacos/工具等交互与设计详述
- docs/发版.md：GitHub Actions 打 tag 出包（不写进 README 正文）
- README_en.md：英文摘要


---

## 发版时怎么用

1. 打 tag：`v0.6.x` 或 `v0.6.x-dbx-x.N`
2. GitHub Actions 出包（未签名 macOS：右键打开）
3. 把上面 Unreleased 里已交付的条目挪到对应版本小节

## 不写进「已完成」的
- 应用里尚未可用的半成品
- 上游通用能力（AI、基础查询网格等）冒充本仓库独创
