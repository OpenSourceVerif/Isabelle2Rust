# RustLight 前端快照

Stage 2 使用 Isabelle2025 会话 RustLight_Frontend_Split 导出的 29 个 Rust 源文件和 Cargo.toml。源自 [RustLightAST 5426dea](https://github.com/OpenSourceVerif/RustLightAST/commit/5426dea32b06008475ca0fcc3533c80a4ced4014) 的前端、语法与基础类型。导出工具使用 Isabelle2Rust 948e329，Rust 工具链为 1.94.0。来源定理为 [parser_printer_module_roundtrip](https://github.com/OpenSourceVerif/RustLightAST/blob/5426dea32b06008475ca0fcc3533c80a4ced4014/theories/frontend/parser_correctness/Roundtrip_Module.thy#L1104)。该定理覆盖解析所得模块的打印往返。优化改写的正确性需要独立验证。

在 Isabelle2Rust 根目录运行 `make oa-frontend` 校验本地快照。日常构建无须 Isabelle 或相邻仓库。重新生成时在干净的同级工作目录检出以上两个版本，在 Isabelle2Rust 下执行以下命令。

```sh
isabelle build -b -e -d . -d ../RustLightAST/theories RustLight_Subtraction_Check RustLight_Frontend_Split
```

导出目录是 `../RustLightAST/theories/frontend/generated/split/export1`。在该目录执行 `shasum -a 256 -c /path/to/Isabelle2Rust/rustlight/SHA256SUMS` 复核内容。升级时把生成的 src 和 Cargo.toml 一起更新，复核文件清单、来源与两层回归。手写适配逻辑放在 optimize 中。
