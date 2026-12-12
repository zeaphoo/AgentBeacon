# AGENTS.md

本文件约定在此仓库工作的 AI / 自动化代理（以及人类贡献者）需要遵守的规则。

## 变更说明（CHANGELOG / Release notes）

- `CHANGELOG.md`（英文）与 `CHANGELOG.zh-CN.md`（中文）每个版本都要有对应小节：
  `## [x.y.z] - YYYY-MM-DD`。
- 条目只写**用户可感知的功能变化**（新增 / 修复 / 变更 / 移除），例如“支持某款灯”“某个状态改成常亮”。
  **不要写实现细节**：内部函数、常量、UUID、协议命令、轮询/重发间隔、脚本名、类名等应留在
  提交信息或代码注释里。
- 中英文条目一一对应、语义一致。
- Release notes 由 `scripts/release-notes.sh` 生成，顺序固定为**英文在前、中文在后**；
  不要手工调整这个顺序。

## 版本与发版

- 版本号必须在这几处保持一致：`Cargo.toml`（workspace）、`web/package.json`、
  `desktop/src-tauri/tauri.conf.json`、根 `package.json`。
- 发版前运行 `./scripts/check-versions.sh`，并确认
  `./scripts/release-notes.sh <version>` 能取到中英文条目。
- 发版流程：更新版本与 CHANGELOG → 提交 `chore(release): x.y.z` → 打 `vx.y.z` tag →
  推送提交与 tag → 等待 Release workflow 全绿（`gh run watch <run-id>`）。

## 提交

- 沿用 Conventional Commits：`feat(scope): ...`、`fix(scope): ...`、`chore(release): ...` 等。
- 一个提交聚焦一件事；发版提交单独一个，不要和功能改动混在一起。

## 验证

- Rust：`cargo fmt --all`、`cargo test --workspace`、`cargo clippy --workspace --all-targets`。
- Web：`cd web && npx vitest run`（或 `pnpm test`）。
