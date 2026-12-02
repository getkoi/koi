# Project name: koi

The repository and product brand are **koi**. **junji** is one method skill this project exports.
The on-disk working folder is **`.koi/`** (framework ADR-0003). Runtime components stay **yokai** (fail-fast driver), **tengu**
(harness), and **tori** (ACP port). Product setup is the separate **`koi`** CLI (`init` /
`doctor`) — see driver ADR-0015. Marketing, GitHub, plugin id, and site chrome use koi; method
verbs keep the junji name. [Framework ADR-0011](../../../../docs/adr/0011-junji-repository.md) later moved the skill source to getkoi/junji;
[framework ADR-0014](../../../../docs/adr/0014-one-repository.md) brought it back as `skills/junji/` in this one repository.
