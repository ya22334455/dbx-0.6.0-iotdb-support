# DBX-X

基于 [t8y2/dbx](https://github.com/t8y2/dbx) 改造的非官方运维增强桌面客户端（Apache-2.0）。  
在 SQL IDE 底座上，增加消息中间件、IoTDB、SSH/SFTP、配置中心、对象存储与现场联调能力。

**本项目文档**：[用户手册](docs/用户手册.md) · [更新记录](CHANGELOG.zh-CN.md) · [发版说明](docs/发版.md) · [English](README_en.md)  
**上游项目**：[t8y2/dbx](https://github.com/t8y2/dbx)（官方说明与 SQL/AI 等底座能力见上游仓库）  
**安装包**：[Releases](https://github.com/ya22334455/dbx-0.6.0-iotdb-support/releases)

> 与上游作者及 dbxio 无隶属关系。请使用本仓库 Releases，勿与上游官方发行版混用。

---

## 功能特性

### 消息中间件

每种类型均为独立面板 + 后端驱动（非伪 SQL 表）：

| 类型 | 具体能力 |
|------|----------|
| **Kafka** | 消费组 Lag（可复制 Markdown）、Offset 重置、消息重放（条数/目标 Topic/是否保分区）、预览消费（earliest/latest/自定义 offset）、生产（key/payload/partition/headers）、Topic 与 Broker 配置只读、集群健康、ACL 描述、Topic 创建/删除 |
| **MQTT** | 多 Topic 订阅（换行或逗号分隔）、自动按间隔接收、发布与连发（次数/间隔）、Broker 状态（CONNACK 摘要）、Retained 清理、连接级遗嘱参数、Topic 收藏 |
| **RabbitMQ** | 队列/交换机列表、Peek 窥视消息、发布、队列绑定 Exchange、Purge、队列/交换机创建删除、消息搬运（预览后复制到目标队列，可选是否删源） |
| **ActiveMQ** | 队列/主题列表与计数、Browse 只读浏览、Topic Live 接收、发布、Purge、目标创建删除、消息搬运（预览确认） |
| **RocketMQ** | Topic 列表、按时间窗预览（近 15 分钟/1 小时/今天/自定义）、发布（tag/key/payload）、Topic 创建删除 |
| **NATS** | JetStream Stream 列表、消息浏览与 Live、发布（subject/headers/reply）、Stream 创建/删除/Purge |
| **Pulsar** | Topic 列表、earliest/latest/自定义预览、发布（key/payload/properties）、Topic 创建删除 |

写类操作（发送、删除、清空、重放、重置 offset 等）受生产环境写保护约束。

### Apache IoTDB

- 分层浏览：数据库（存储组）→ 设备 → 测点（类型/编码/压缩/Tags/Attributes）  
- 数据预览：分页查询、展示最近执行的 SQL  
- 写入：创建普通时序、创建对齐时序、写入单条 record、设置 TTL  
- 删除：删除时序、按条件删除数据  
- CSV：导入到指定设备、预览结果导出  
- 连接：`iotdb://` 解析；存储组路径保留点号（如 `root.test`）  

### SSH 与 SFTP

| 模块 | 具体能力 |
|------|----------|
| 终端 | 多标签、xterm 自适应与主题、与 SFTP 分栏布局记忆 |
| 命令库 | 参数化模板（端口/路径/关键字/容器等）；分类含系统资源、文件查找、网络与 DNS/TLS、进程与 systemd、Docker、UFW/Firewalld、常用中间件提示 |
| 收藏 | 按连接保存命令，支持分组、导入/导出 |
| 隧道 | 本地端口转发、列表启停、复制本地地址、连通探测（probe）、最近预设 |
| SFTP | 大目录虚拟列表、多选、文本预览与在线编辑写回、新建/重命名/删除、上传下载与进度/取消、按类型扩展名深度搜索并定位、路径收藏、操作历史 |
| 终端联动 | 从 SFTP 发送 `cd`、`tail -f`、`chmod +x`、`vim` 等 |
| Docker | 在 SSH 会话内查看容器、日志、start/stop/restart（非独立连接类型；写操作走门禁） |

### 配置中心、存储与可观测

| 类型 | 具体能力 |
|------|----------|
| **Nacos** | 命名空间增删改；配置编辑；按类型格式化（JSON/YAML/XML/Properties，与文本工具同一引擎）；配置复制（同命名空间自动生成 `.copy` dataId）；命名空间克隆（可同时复制服务）；配置历史、行级 diff、回滚；配置导入导出；服务与实例（启停、权重） |
| **ZooKeeper** | 节点浏览与读写、创建删除、子树导入导出、Watch 事件 |
| **etcd** | 路径风格浏览、get、put/delete（写门禁） |
| **S3 / MinIO / RustFS** | 统一 `s3` 类型 + profile；Bucket/前缀/对象列表；下载；预签名 GET；文本上传/删除/建前缀；收藏；复制连接摘要（不含密钥） |
| **Elasticsearch** | 索引健康、分片状态、磁盘/分配相关只读、ILM、模板与 Mapping、健康摘要复制 |
| **Prometheus** | PromQL Instant 查询、Target 列表过滤、Build Info |

### Redis

- 键浏览：SCAN 分页/加载更多、按 `:` 分组树、模糊搜索、收藏、创建 Key  
- 命令面板：危险命令分级（禁止 / 需确认 / 允许），例如禁止 `KEYS`、`FLUSHALL`、`EVAL` 等  
- 运维面板：Key 复制、SLOWLOG、CLIENT LIST、集群节点与槽位概览  

### 内置工具

| 工具 | 具体能力 |
|------|----------|
| 文本工具 | 格式化（JSON/YAML/XML/Properties/SQL）；编解码（URL/Base64/Base64URL/Hex/Unicode/HTML/JSON 字符串/JWT）；MD5/SHA-256；行排序去重；时间戳；动作钉选、最近使用、输入智能猜测、偏好本地持久化 |
| 网络诊断 | 按当前连接分步检测（协议信息、可选 SSH 隧道探测、TCP、HTTP），输出耗时与详情，可复制报告 |

### 连接组织与安全

- 侧栏分组：数据库、消息中间件、SSH/文件、配置中心等  
- 环境标识：生产 / 非生产 / 未知（显式配置优先），侧栏角标  
- 生产或未知环境下的危险写操作：默认锁定，会话内解锁后方可执行  
- 连接测试结果仅展示后端真实返回（如版本、broker 数量），不编造字段  

SQL 编辑器、AI、数据网格、ER/Diff 等底座能力见 **[上游 DBX](https://github.com/t8y2/dbx)**，本页不重复展开。

完整使用说明与快捷键：[docs/用户手册.md](docs/用户手册.md)

---

## 安装

1. 从 [Releases](https://github.com/ya22334455/dbx-0.6.0-iotdb-support/releases) 下载对应平台包  
2. Windows：解压运行  
3. macOS 双芯片安装包（Apple Silicon 选 `*_aarch64.dmg`，Intel 选 `*_x64.dmg`）；未公证包首次打开请右键 → 打开，或执行 `xattr -cr "/Applications/DBX-X.app"`  

多平台自动构建（维护者）：[docs/发版.md](docs/发版.md)

---

## 从源码运行

需 Node.js、pnpm、Rust 及 Tauri 桌面依赖。

```bash
pnpm install
pnpm dev:tauri
```

---

## 许可证

[Apache-2.0](LICENSE)

基于 [t8y2/dbx](https://github.com/t8y2/dbx) 的衍生作品，请遵守许可证与 NOTICE 要求。  
本仓库为非官方修改版，问题请在本仓库反馈。

## 致谢

感谢 [t8y2/dbx](https://github.com/t8y2/dbx) 开源的桌面客户端底座。
