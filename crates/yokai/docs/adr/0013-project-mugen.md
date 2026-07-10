# Project name: mugen

The repository and product brand are **mugen**. **junji** is one method skill this project exports.
The on-disk working folder is **`.mugen/`** (framework ADR-0003; supersedes the `.junji/` name in
ADR-0012 / earlier ADRs). Runtime components stay **yokai** (fail-fast driver), **tengu**
(harness), and **tori** (ACP port). Product setup is the separate **`mugen`** CLI (`init` /
`doctor`) — see driver ADR-0015. Marketing, GitHub, plugin id, and site chrome use mugen; method
verbs keep the junji name.
