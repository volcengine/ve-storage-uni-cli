# 用户收藏（Favorite）

`favorite` 提供当前 OAuth 用户在单个 Space 内的收藏添加、取消和检索能力，仅使用规范 V2 路由。

## 使用

`favorite` 归属 Low-Level Commands；根 `--help` 只展示 `favorite` 入口，
`favorite --help` 展开 `add` / `remove` / `search`。Describe 与 capabilities 使用 `low-level`
层级（筛选可写 `--layer low_level`）；导出的 Skill 归属 `adrive-favorite`，
MCP 工具名称（`ve_adrive_favorite_add` / `ve_adrive_favorite_remove` / `ve_adrive_favorite_search`）及参数保持一致。

复用 `ve-adrive-cli auth login` 的 OAuth profile、实例绑定和 Token 续期；
需要 `file:preview` 权限，不接受 AK/SK 或 Unified 签名替代用户授权，不自动登录或切换管理员身份。

```bash
ve-adrive-cli favorite add adrive://instance-id/space-id/docs/report.pdf --output json
ve-adrive-cli favorite add adrive://instance-id/space-id/docs/ --output json
ve-adrive-cli favorite remove adrive://instance-id/space-id/docs/report.pdf --output json
ve-adrive-cli favorite search adrive://instance-id/space-id --name report --limit 20 --output json
```

也可改用显式 ID 选择器：`--instance`、`--space`，以及 `add`/`remove` 的 `--path`。
选择器为 ID，不混用 URI 与显式选择器，不支持 `--by-name`。
目标路径为无前导 `/` 的相对路径，目录必须以 `/` 结尾。
`--name` 用于按名称模糊检索（去首尾空白后最多 100 个 Unicode 字符；省略或传入空白即列举全部）；
全局 `--query` 仍用于 JMESPath 输出过滤，不会发送给服务端。

## 契约

- 仅 POST 实例业务域名的规范 V2 路由：
  - `POST /v2/favorite/add`（请求体 `SpaceId`、`Path`，要求精确 HTTP 204 空响应体，不自动重试）
  - `POST /v2/favorite/remove`（请求体 `SpaceId`、`Path`，要求精确 HTTP 204 空响应体，不自动重试；缺失文件/目录/收藏引用服务端幂等，且不删除源文件）
  - `POST /v2/favorite/search`（请求体 `SpaceId` 及可选 `Query`、`Limit`、`Marker`，返回 `Items` 与 `NextMarker`，只读请求支持安全重试）
- 公共 endpoint `https://idsapi.volces.com` 和 `https://idsapi-boe.volces.com` 自动定位到
  `<InstanceId>.idsapi.volces.com` 或 `<InstanceId>.idsapi-boe.volces.com`（保留 scheme 与端口）；
  已带其他实例子域名时直接拒绝；自定义接入地址保持原样，OAuth 实例绑定在每次请求及续期后校验。
- `add` / `remove` 返回 CLI acknowledgement：`{operation, instance_id, space_id, path, status: "succeeded", request_id}`，
  不伪造即时 `Starred` 状态；检索与 `ListFiles` 可见性可能有短暂索引延迟。
- `search` 返回 `{items, next_marker, request_id}` 并附带标准 `pagination.next_marker`。
  权限过滤可能产生短页或空页但 `next_marker` 仍非空，需将 `next_marker` 原样传回 `--marker`，直到为空。
- `--describe` 与 `--dry-run` 严格离线执行，不读取 Token、不访问网络、不写文件。
- 本次不修改 V1 `ls`（当前 `ls` 走 V1 文件列举接口，不包含 V2 `Starred` 字段）。

## 验证

运行本地单测、帮助/发现一致性测试与离线 HTTP 回归：

```bash
cargo test -p ve-adrive-cli-core --locked --offline
cargo test -p ve-storage-uni-cli --test help_option_scope --test metadata_consistency_test --locked --offline
cargo build --locked --offline
cargo build --locked --offline --manifest-path packaging/cargo/ve-adrive-cli/Cargo.toml --target-dir target
python3 tests/favorite_regression.py target/debug/ve-storage-uni-cli target/debug/ve-adrive-cli
python3 tests/command_presentation_regression.py target/debug/ve-storage-uni-cli target/debug/ve-adrive-cli
```
