# NBS 数据库备份与恢复手册（NBS-015）

本文档对应《NBS 详细技术设计说明书 V1.2》第 14 节（备份和运维）及第 15.1 节（恢复测试），说明 PostgreSQL 自动备份、完整性校验、定期恢复演练与手动应急恢复流程。

## 1. 可靠性目标（V1.2 第 14 节基线）

| 指标/策略 | 第一版目标 | 实现方式 |
| --- | --- | --- |
| RPO（恢复点目标） | ≤ 24 小时 | 每日凌晨 03:00 执行一次全量逻辑备份（`pg_dump -Fc`） |
| RTO（恢复时间目标） | ≤ 4 小时 | 定期演练验证恢复流程与脚本可用性 |
| 保留周期 | 至少 30 天 | `pg-backup.sh --retain-days 30` 自动清理超期备份与 `.sha256` 文件 |
| 完整性校验 | 每次备份与恢复前必检 | 备份后校验非空与 `pg_restore --list`；恢复前先校验 `.sha256` |
| 恢复演练 | 每周至少一次 | `pg-restore-verify.sh` 恢复至独立临时库校验后自动销毁 |
| 存储隔离 | 备份与生产库分开存储 | 生产环境必须将 `/opt/nbs-backups` 同步至异地存储或对象存储 |
| 审计日志 | 记录成功/失败状态 | 每次执行写入 `/opt/nbs-backups/backup.log`（结构化键值行，不含密码） |

> 若后续业务要求更低的数据丢失窗口（如 RPO ≤ 15 分钟），需在此基础上叠加 **WAL 归档 / PITR（时间点恢复）** 与流复制备库。

## 2. 脚本与目录约定

| 路径 | 用途 |
| --- | --- |
| `deploy/backup/pg-backup.sh` | 自动备份脚本（仓库源文件） |
| `deploy/backup/pg-restore-verify.sh` | 完整性校验与临时库恢复演练脚本（仓库源文件） |
| `/opt/nbs-infra/backup/` | 远端服务器脚本部署目录（权限 `700`） |
| `/opt/nbs-backups/` | 默认备份输出目录（文件权限 `600`，`umask 077`） |
| `/opt/nbs-backups/backup.log` | 备份执行日志（纯 ASCII 结构化键值格式） |

脚本特性：
- UTF-8 无 BOM、LF 换行、兼容 GNU bash 4.2+（CentOS 7）。
- 若目标数据库启用了密码认证，通过环境变量 `PGPASSWORD` 传入，脚本内部仅使用 `docker exec -e PGPASSWORD` 按变量名透传，绝不在命令行、日志或标准输出中回显密码。
- `pg-backup.sh` 先写入临时文件，校验非空及 `pg_restore --list` 目录可读后，再原子重命名为 `nbs_<db>_<YYYYMMDDTHHMMSSZ>.dump` 并生成同名 `.sha256` 文件，失败自动清理临时文件。
- `pg-restore-verify.sh` 严格按顺序执行：校验 `.sha256`（与目标文件名匹配）→ 重建临时库 → `pg_restore --no-owner --no-privileges --exit-on-error` → 校验 `public` 表数与关键表（`stores`、`roles`、`permissions`、`menus`、`users`、`business_daily`）行计数 → 自动 `DROP DATABASE` 清理临时库。
- **硬性保护**：`pg-restore-verify.sh` 硬编码拒绝将 `nbs_dev`、`postgres`、`template0`、`template1`（不区分大小写）作为 `--verify-db`，防止误覆盖正式库或系统库。

## 3. 参数说明

### 3.1 `pg-backup.sh`

```bash
/opt/nbs-infra/backup/pg-backup.sh \
  --container nbs-postgres \
  --db nbs_dev \
  --user postgres \
  --out-dir /opt/nbs-backups \
  --retain-days 30
```

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `--container` | `nbs-postgres` | PostgreSQL 容器名 |
| `--db` | `nbs_dev` | 需备份的数据库名 |
| `--user` | `postgres` | 执行 `pg_dump` 的数据库用户 |
| `--out-dir` | `/opt/nbs-backups` | 备份文件与 `backup.log` 输出目录 |
| `--retain-days` | `30` | 自动清理超过该天数的同库历史备份及 `.sha256` |

### 3.2 `pg-restore-verify.sh`

```bash
/opt/nbs-infra/backup/pg-restore-verify.sh \
  --backup /opt/nbs-backups/nbs_nbs_dev_20261219T130231Z.dump \
  --container nbs-postgres \
  --admin-user postgres \
  --verify-db nbs_restore_verify
```

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `--backup` | （必填） | 待校验的 `.dump` 文件路径（同目录下须存在对应 `.sha256`） |
| `--container` | `nbs-postgres` | PostgreSQL 容器名 |
| `--admin-user` | `postgres` | 具备建库/删库权限的管理员用户 |
| `--verify-db` | `nbs_restore_verify` | 临时验证库名（严禁为 `nbs_dev`/`postgres`/`template0`/`template1`） |

## 4. Cron 定时任务配置示例

部署后确认 `crond` 运行正常（`systemctl is-active crond`）。通过 `crontab -e` 添加以下配置：

```cron
# 每日凌晨 03:00 执行 PostgreSQL 全量备份并保留 30 天
0 3 * * * /opt/nbs-infra/backup/pg-backup.sh --container nbs-postgres --db nbs_dev --user postgres --out-dir /opt/nbs-backups --retain-days 30 >> /opt/nbs-backups/cron.log 2>&1

# 每周日凌晨 04:00 对最新一份备份执行完整恢复演练（不触碰正式库）
0 4 * * 0 LATEST="$(ls -1t /opt/nbs-backups/nbs_nbs_dev_*.dump 2>/dev/null | head -n 1)" && [ -n "$LATEST" ] && /opt/nbs-infra/backup/pg-restore-verify.sh --backup "$LATEST" --container nbs-postgres --admin-user postgres --verify-db nbs_restore_verify >> /opt/nbs-backups/verify.log 2>&1
```

> 若生产环境需要密码认证，建议通过权限为 `600` 的环境文件或 Docker secret/只读挂载注入 `PGPASSWORD`，不要直接明文写在 crontab 中。

## 5. 异地备份建议

当前开发/联调环境备份位于宿主机 `/opt/nbs-backups/`，与 PostgreSQL 容器同机，仅能防范逻辑误操作与容器故障，**无法防范宿主机磁盘损坏或整机故障**。生产环境应叠加异地副本（遵循 3-2-1 原则）：

1. **对象存储（推荐）**：每日备份完成后通过 `rclone copy` 或云厂商 CLI 将 `.dump` 与 `.sha256` 同步至独立账号/地域的 OSS/S3/COS 存储桶，开启服务端加密（SSE）与对象版本控制/合规保留策略（≥ 30 天）。
2. **备用存储主机**：如暂无对象存储，可通过受限 SSH 密钥用 `rsync -az --checksum` 同步至另一物理机或 NAS。
3. **传输后复核**：异地拉取后定期执行 `sha256sum -c` 与 `pg-restore-verify.sh`，确保跨机副本可真正恢复。
4. **告警监控**：接入监控检查 `backup.log` 最近 26 小时内是否存在 `status=OK` 且文件大小无异常骤降；若缺失或出现 `status=FAIL`，立即告警。

## 6. 手动应急恢复步骤

当正式数据库发生误删、损坏或需要回滚时，按以下顺序操作：

1. **选定备份并核验校验和**：
   ```bash
   cd /opt/nbs-backups
   ls -lh nbs_nbs_dev_*.dump
   sha256sum -c nbs_nbs_dev_<TIMESTAMP>.dump.sha256
   ```
2. **先在临时库演练验证**（确认备份可用且数据完整）：
   ```bash
   /opt/nbs-infra/backup/pg-restore-verify.sh \
     --backup /opt/nbs-backups/nbs_nbs_dev_<TIMESTAMP>.dump \
     --container nbs-postgres \
     --admin-user postgres \
     --verify-db nbs_restore_verify
   ```
3. **停止应用写入**（停掉 `api-server` 或切入维护模式），避免恢复期间产生新写入造成状态不一致。
4. **保留故障现场快照**：如主库仍可读，先对当前库做一次带时间戳的应急导出（便于事后排查或局部补数）。
5. **推荐方式：恢复到新库并核对后切换**：
   ```bash
   RESTORE_DB="nbs_dev_recovered"
   docker exec nbs-postgres psql -U postgres -v ON_ERROR_STOP=1 \
     -c "CREATE DATABASE \"${RESTORE_DB}\" OWNER nbs_dev TEMPLATE template0 ENCODING 'UTF8';"

   docker exec -i nbs-postgres pg_restore \
     --no-owner --no-privileges --exit-on-error \
     -U postgres -d "${RESTORE_DB}" \
     < /opt/nbs-backups/nbs_nbs_dev_<TIMESTAMP>.dump
   ```
   > 恢复后注意检查对象属主（`--no-owner` 下表属主为执行恢复的用户，若业务账号非超级用户，可在恢复时改用对应业务属主或在恢复后统一 `REASSIGN`/授权）。
6. **核对数据完整性**：
   - 检查 `schema_migrations` 版本与已执行迁移一致；
   - 核对 `public` schema 表数量及核心表（`stores`、`roles`、`permissions`、`menus`、`users`、`business_daily`）行计数；
   - 确认无异常后，断开旧库连接，重命名切换（或更新应用 `DATABASE_URL`）：
     ```sql
     SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname IN ('nbs_dev', 'nbs_dev_recovered') AND pid <> pg_backend_pid();
     ALTER DATABASE nbs_dev RENAME TO nbs_dev_broken_20261219;
     ALTER DATABASE nbs_dev_recovered RENAME TO nbs_dev;
     ```
7. **启动应用并执行烟雾测试**：验证健康检查、登录、RBAC 权限、动态菜单与营业日报查询正常后再恢复对外流量；确认稳定前暂不删除旧库 `nbs_dev_broken_*`。

## 7. 本次实测演练记录（2026-12-19）

- **演练环境**：`192.168.176.130`（CentOS 7，GNU bash 4.2.46，容器 `nbs-postgres` / `postgres:16.16-alpine3.23`）
- **脚本部署位置**：`/opt/nbs-infra/backup/pg-backup.sh`、`/opt/nbs-infra/backup/pg-restore-verify.sh`（权限 `700`，已通过 `bash -n` 语法检查）
- **演练时间**：`2026-12-19T13:02:31Z`（CST `2026-12-19 21:02:31`）

### 7.1 备份实测结果

- 产出文件：`/opt/nbs-backups/nbs_nbs_dev_20261219T130231Z.dump`（`80172` bytes，权限 `600`）
- 校验文件：`/opt/nbs-backups/nbs_nbs_dev_20261219T130231Z.dump.sha256`
- SHA-256：`f83a201b1174ecf9e4f61b5560009bd149bd9b957d41c01d008426e1d377b426`
- TOC 目录项：`169`
- 清理超期文件数：`0`
- 耗时：`0s`
- 状态：`status=OK`（已写入 `/opt/nbs-backups/backup.log`，无密码泄露）

### 7.2 恢复演练结果

- 命令：`pg-restore-verify.sh --backup /opt/nbs-backups/nbs_nbs_dev_20261219T130231Z.dump --container nbs-postgres --admin-user postgres --verify-db nbs_restore_verify`
- SHA-256 预检：通过
- 恢复结果：`RESULT=PASS`（耗时 `1s`）
- `public` schema 基础表数量：`21`（与主库 `nbs_dev` 完全一致）
- 关键表行计数核对（恢复库 vs 主库 `nbs_dev`）：

| 表名 | 恢复库行数 | 主库 `nbs_dev` 行数 | 核对结果 |
| --- | ---: | ---: | --- |
| `stores` | 1 | 1 | 一致 |
| `roles` | 5 | 5 | 一致 |
| `permissions` | 32 | 32 | 一致 |
| `menus` | 14 | 14 | 一致 |
| `users` | 2 | 2 | 一致 |
| `business_daily` | 4 | 4 | 一致 |

- 全量 21 表比对：`diff` 比对全部 21 张表行计数完全一致（`PARITY_CHECK=PASS`）。
- 临时库清理：`cleanup=DROPPED`，演练后 `pg_database` 仅保留 `nbs_dev`、`postgres`、`template0`、`template1`。

### 7.3 负面安全测试结果

| 测试用例 | 退出码 | 预期与实际结果 |
| --- | ---: | --- |
| `--verify-db nbs_dev` | `2` | 硬拦截拒绝，未触碰主库 |
| `--verify-db postgres` | `2` | 硬拦截拒绝，未触碰系统库 |
| `--verify-db NBS_DEV` | `2` | 大小写不敏感硬拦截拒绝 |
| 篡改 `.sha256` 校验值（临时副本） | `1` | 步骤 1 校验失败即退出（`cleanup=NOT_NEEDED`），未建库 |
