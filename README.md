# SQL Manager

本地 SQL 管理工具。在自己的电脑上粘贴 SQL、选择 MySQL 连接并执行，每条脚本自动保存成独立 `.sql` 文件。执行状态和打包状态分开记录。需要上线时，手动选择文件、调整顺序，合并成一份可离线使用的部署 SQL。

当前版本只支持 MySQL。没有账号、没有团队共享库、不会自动备份或回滚目标数据库，也不会自动执行未确认的 SQL。

## 环境

开发目录应放在 Linux 本机磁盘（例如 WSL 的 `~/projects`），不要放在 `/mnt/c`。

已验证的工具链：

- Node.js 22、npm 10
- Rust 1.100（rustup，安装在用户目录）
- Ubuntu 24.04

Linux 图形界面和安装包还需要系统库。当前环境没有 sudo，这些包装不上，所以这里只能编译核心库和前端，不能生成 deb / AppImage，也不能在 WSL 里打出 Windows 安装包。

```bash
sudo apt update
sudo apt install -y libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev \
  pkg-config libsqlite3-dev libsecret-1-dev libdbus-1-dev patchelf
```

Rust 如果装在用户目录，新开终端需要先执行：

```bash
. "$HOME/.cargo/env"
```

## 常用命令

```bash
npm install
npm test
npm run build
npm run tauri dev
npm run tauri build
```

`npm test` 只跑 Rust 核心测试，并关闭 `gui` feature，因此不需要 WebKit。

`npm run build` 做前端类型检查并打包页面。界面要在 Tauri 窗口里使用，单独打开 `dist` 无法调用本地数据库。

启用系统凭据库后再构建：

```bash
npm run tauri build -- --features os-keyring
```

## 密码

密码不会写入 SQLite。

- 默认构建使用应用数据目录里的 AES-256-GCM 文件：`secrets/master.key`（权限 0600）和 `secrets/credentials.json`。
- 安装 `pkg-config` 和 `libdbus-1-dev` 后，用 `--features os-keyring` 优先走操作系统凭据库。探测失败时仍会退回加密文件。Windows 上这个 feature 使用系统凭据管理器，不需要 dbus。

备份 zip 只包含 `database/`、`sql/`、`exports/`，不包含密码和日志。

## 数据目录

由 Tauri 的应用数据目录决定，不写在安装目录里。

- Linux：`~/.local/share/com.bozz.sqlmanager`
- Windows：`%APPDATA%\com.bozz.sqlmanager`

目录内容：

- `database/metadata.db`：连接、文件元数据、执行历史、部署包
- `sql/`：SQL 正文，文件名形如 `YYYYMMDD_HHmmss_NNN_slug.sql`
- `exports/`：合并后的部署 SQL
- `logs/app.log`
- `secrets/`：本机密码
- `backups/`：备份包和恢复前的副本

SQL 正文只存在文件里。元数据里的路径是相对路径。执行和打包时记录 SHA-256；之后如果文件被改过，执行状态显示“内容已修改”，部署包显示“内容已过期”。

## 执行规则

多条语句按顺序逐条执行，不会包进一个事务。某条失败就停止，并记录失败的是第几条。DROP / TRUNCATE 必须确认；没有 WHERE 的 DELETE / UPDATE 会警告。确认发生在自动保存之后、连接数据库之前。空 SQL 和超过 5 MB 的内容会被拒绝。部分 DDL 即使失败也无法回滚。

## 安装包

`tauri.conf.json` 的打包目标是 `all`。

- 在 Linux 上，装好上面的系统库之后，`npm run tauri build` 生成 deb 和 AppImage，产物在 `src-tauri/target/release/bundle/`。
- Windows 安装包（nsis / msi）必须在 Windows 上构建。建议同时加上 `--features os-keyring`。

本仓库当前这次开发没有生成安装包，也没有连接真实 MySQL 做执行验证。
