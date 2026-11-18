# opt 分支 TODO：沿 TOSEM 框架逐步整理 Stage2

更新日期：2026-11-18。当前只做需求梳理和方案讨论，尚未开始优化代码重构。

本清单维护在 Isabelle2Rust 的 `opt` 分支，以 `translate/` 到 `optimize/` 的完整流程为上下文；当前讨论重点仍是 Stage2 的全局分析需求。

## 工作边界与基线

- TOSEM 已提交，目前没有返修意见。以已提交论文的方法为基础，优先修复实现缺口、统一分析信息、保留已有能力。
- 保留 Stage1 / Stage2 分工，以及 Copy、Borrow、Mut、LastUse 和各项结构清理的职责。
- 论文已有全局 Borrow 不动点、`Safe` / `PreferOwned` 区分，以及 LastUse 的 `Owned`、`LastUse`、`NoLiveBorrow` 条件。共享实现和提高分析精度不应被描述成首次提出这些思想。
- 每次只展开一个区块中的一个问题。先说明问题、论文依据和例子，再讨论设计；本清单不是一次性实施授权。
- Isabelle2Rust 分支起点：`main`、`dev` / `ed437cf`。
- 对应 RustLightOA 基线：`main` / `658297f2e566d654908590941a5690f0cc2d8ddf`。
- 参考分支：RustLightOA `origin/rocq2rust` / `0e085a45e24d012a870150f4d9ceba1006a93dd2`。以下比较固定于此提交，只完成相关代码和文档的阅读，未运行该分支测试。

## A. 明确论文允许的修改范围

状态：已有初步分类，后续每项变更都按此检查。

| 修改类别 | 本轮处理原则 | 论文对应位置 |
| --- | --- | --- |
| 共享类型信息、绑定身份、分析入口，消除重复实现 | 优先考虑；保持原有分析含义和优化能力 | §5 的分析上下文与各项规则 |
| 提高活跃性、借用来源、匹配类型判断的精度 | 可逐项改进；说明支持范围和新增案例 | §5.2 的 R-Move；§5.3 的 Safe 与结构借用 |
| 调整 PreferOwned 的判断条件或接口选择 | 单独讨论、单独验证，不能当成纯重构 | §5.3 的规则及下降迭代 |
| 用完整成本模型联合选择接口、移动和复制 | 暂缓，属于方法扩展 | 需要重新描述算法、终止条件及实验 |
| 修改数据表示、引入常量缓存或新的专门化体系 | 暂缓，不作为搭建基础框架的前提 | 超出当前重构范围 |

- [ ] 建立“论文规则—当前代码—已有用例”的简表，区分实现缺陷、覆盖不足和策略变化。
- [ ] 保留 Copy 的泛型专门化、Mut 更新链恢复等既有能力，不能因为参考分支不再使用就删除。
- [ ] 单独记录新实现的实验结果；已提交论文中的性能数据不自动适用于新实现。

## B. 理顺到底需要哪些全局分析（当前阶段）

这一阶段先回答“需要知道什么、谁提供、谁使用”，不决定新模块结构、IR、求解器或重写顺序。
全局分析首先指当前生成包内的跨模块、跨函数关系，不预设要分析任意 Rust 程序及所有外部依赖。

| 信息层次 | 首先需要梳理的信息 | 对应的现有使用者 |
| --- | --- | --- |
| 包级声明与类型事实 | 模块与导入、类型身份、字段、别名、函数签名；源程序已有的 Copy 与本轮推断、实际生成的 Copy 分开 | Copy、Borrow、Match |
| 函数内值流 | 词法绑定、遮蔽、赋值前后的值、求值顺序、分支、字段来源、临时结果、活跃借用 | LastUse、Borrow 的局部匹配、Mut、Closure |
| 跨函数摘要 | 调用关系、Copy 条件、参数需求与 Borrow 位置；返回引用来源和闭包逃逸信息是否需要、需要到什么粒度 | Copy 与 Borrow 的全局迭代、LastUse 的调用判断 |
| 分析边界与有效期 | 未知调用、无法解析的源码、外部调用者、生成器假设；事实属于原始函数、LastUse 预览还是改写后的函数 | 所有分析和清理 |

- [ ] 确定分析范围：哪些模块共同分析，哪些声明只能读取，哪些接口允许协同改写；未知情况保留什么行为。
- [ ] 列出上表每项事实的来源、使用者、未知时的处理方式，以及哪些改写会使它失效。
- [ ] 区分函数内分析与跨函数传播。活跃性并不因为共享基础设施就必须变成全程序求解；只传播确有需要的摘要。
- [ ] 梳理 Copy / Borrow 现有不动点的依赖，以及 Borrow 使用 LastUse 预览的必要信息；先解释现状，不直接换算法。
- [ ] 对照论文明确 `Safe`、`PreferOwned`、`NoLiveBorrow` 分别需要哪些事实，共享事实不等于合并它们的判断条件。
- [ ] 用小例子逐一检验信息是否足够：按值加法；`match &Tree` 的字段引用层数；`&keys(t.clone())` 的结果借用来源；活跃借用与变量遮蔽。
- [ ] 对列表／红黑树补充“调用后保留输入”和“可以消费输入”两类情境，只记录策略取舍，不在此阶段恢复暂缓规则。

本阶段完成标志：得到一份可讨论的信息清单和依赖关系，能用上述例子说明哪些事实缺失、哪些判断已有。完成后停下来逐项讨论，不自动进入实现。

## C. 搭建最小共享基础（待 B 明确后讨论）

- [ ] 选一个当前确实重复或不一致的信息点，讨论如何提供共同查询。
- [ ] 明确分析结果与当前程序版本的对应关系，避免改写后继续使用过期事实。
- [ ] 讨论库与 CLI 的统一调度入口，先保持现有策略和优化开关。
- [ ] 保留各分析自己的状态和规则；暂不预设完整新 IR、通用资源框架或 rust-analyzer 依赖。

## D. 逐项整理优化环境（暂不展开实现步骤）

每次只选择一行，说明输入事实、规则前提、输出改写和边界，并对照现有用例。

| 优化 | 后续需要讨论的重点 | 状态 |
| --- | --- | --- |
| Copy | 类型事实、条件 Copy、泛型专门化与调用点一致性 | 待讨论 |
| LastUse | Owned / LiveOut / NoLiveBorrow 的证据，借用来源与作用域 | 待讨论 |
| Borrow | Safe / PreferOwned、跨函数摘要、局部匹配与闭包借用，以及与 LastUse 的衔接 | 待讨论 |
| Mut | 更新链身份与 confinement，如何保留当前能力并减少命名依赖 | 待讨论 |
| 结构清理 | Binding、Closure、Match、Boolean、Bound、ComplexType 的前提和共享信息 | 待讨论 |

## E. 验证、记录与同步（随每个小改动推进）

- [ ] 保留现有能力清单和优化开关，明确每次改动影响的用例。
- [ ] 在现有编译回归之外，逐步补充原始／优化后程序的运行结果比较；借鉴参考分支的正例与保守保留反例。
- [ ] 涉及接口选择和复制位置变化时，再比较运行时间及分配；覆盖红黑树、列表、Copy／非 Copy 元素、输入保留／消费等相关情境。
- [ ] 每次记录规则是否变化、论文是否需要更新，不把“能够编译”当成性能或语义等价证明。
- [ ] 每个小阶段稳定后再讨论同步到 Isabelle2Rust `dev` 与 RustLightOA `main` 的范围；当前 `opt` 的探索不自动合入这些分支。

## F. rocq2rust 的保守借鉴清单

这是针对当前需求的初步比较，不是对整个分支的正确性或性能背书。ADR 中部分描述对应历史设计，必须以固定提交的实际代码为准。

| 参考内容 | 与当前优化基线相比值得借鉴的地方 | 需要保留的限制与问题 |
| --- | --- | --- |
| [SourceProgram][program]、[SourceTypeFacts][facts] | 有共同的程序事实入口，并关联源码／模型版本，便于讨论重复查询和事实失效 | 只借鉴职责划分；它还服务于布局改写、缓存和生成辅助函数，不整体复制这些管理结构 |
| [LastUse FlowCore][flow]、[事实适配][flow-facts] | 用绑定编号、控制流边和共享活跃性求解替代按变量名的分散处理；类型查询与求解分开 | FlowCore 仍有保守的 protected 集合，不能等同于完整借用分析；借用来源和求值边界仍需检查。暂不扩大控制流支持范围 |
| [共享机制、保留独立判断][domains] | 共用身份、查询和遍历机制，各分析保留自己的合法性条件 | 适合渐进整理；不因为名字相近就合并所有权、借用和收益分析状态 |
| [完整库入口][pipeline]、[开放库边界][interfaces] | CLI 与库共用流程，区分可以协同改写的调用方与必须保持的外部接口 | 先明确 Isabelle2Rust 的实际边界；不能简单冻结所有 pub，也不能默认外部调用者均可改写 |
| [借用回归][borrow-tests]、[绑定回归][binding-tests] | 编译并运行前后程序，比较结果；覆盖活跃引用、返回引用、遮蔽和 match guard 等场景 | 优先借鉴测试思路与最小案例；不直接引入整套大型环境或声称已经验证通过 |

以下差异暂不采用：

- [取消泛型 Copy 专门化][copy-removal]：参考分支已移除 `_copy` 生成和调用重定向，与保留当前论文能力的要求不一致。
- 参考分支未保留当前独立的 Mut pass，不能直接替换整个流程后假定能力等价。
- 递归字段由 Box 改为 Rc、常量结果缓存、结构 worker 等策略涉及表示和算法变化，留作阅读材料。
- rust-analyzer 编译单元加载、复杂源码版本管理和优化预算不是当前框架整理的默认前提；只有明确缺口需要时再评估。

## G. 暂缓区

- “允许单个字段按值使用时借用整个结构”的放宽策略。
- 用完整成本模型替换 PreferOwned，或联合搜索接口、复制和移动方案。
- 一次性替换所有优化 pass，或整体合并 `rocq2rust`。
- Stage1 冗余 clone 的具体修复；仍保持 Stage1 优先避免、Stage2 辅助清理的定位。
- 没有实际变更或返修要求之前，大幅重写已提交论文及其贡献表述。

[program]: https://github.com/OpenSourceVerif/RustLightOA/blob/0e085a45e24d012a870150f4d9ceba1006a93dd2/src/source_program.rs
[facts]: https://github.com/OpenSourceVerif/RustLightOA/blob/0e085a45e24d012a870150f4d9ceba1006a93dd2/src/source_type_facts.rs
[flow]: https://github.com/OpenSourceVerif/RustLightOA/blob/0e085a45e24d012a870150f4d9ceba1006a93dd2/optimizer/src/last_use/flow_core.rs
[flow-facts]: https://github.com/OpenSourceVerif/RustLightOA/blob/0e085a45e24d012a870150f4d9ceba1006a93dd2/src/last_use_analysis/program_facts.rs
[domains]: https://github.com/OpenSourceVerif/RustLightOA/blob/0e085a45e24d012a870150f4d9ceba1006a93dd2/docs/adr/0052-share-ownership-mechanisms-without-merging-domains.md
[pipeline]: https://github.com/OpenSourceVerif/RustLightOA/blob/0e085a45e24d012a870150f4d9ceba1006a93dd2/src/source_pipeline.rs
[interfaces]: https://github.com/OpenSourceVerif/RustLightOA/blob/0e085a45e24d012a870150f4d9ceba1006a93dd2/docs/adr/0018-preserve-open-library-interfaces.md
[borrow-tests]: https://github.com/OpenSourceVerif/RustLightOA/blob/0e085a45e24d012a870150f4d9ceba1006a93dd2/tests/ownership/last_use_borrow_contracts.rs
[binding-tests]: https://github.com/OpenSourceVerif/RustLightOA/blob/0e085a45e24d012a870150f4d9ceba1006a93dd2/tests/ownership/ownership_binding_contracts.rs
[copy-removal]: https://github.com/OpenSourceVerif/RustLightOA/blob/0e085a45e24d012a870150f4d9ceba1006a93dd2/docs/adr/0078-keep-generic-clone-calls.md
