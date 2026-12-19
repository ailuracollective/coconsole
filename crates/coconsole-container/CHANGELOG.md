# Changelog

## 0.1.0 (2026-12-19)


### Features

* add composition error funnel and in-process runner ([#295](https://github.com/ailuracollective/coconsole/issues/295)) ([526cbd5](https://github.com/ailuracollective/coconsole/commit/526cbd561e463fd4e741ed658aa79077fb052254))
* add console entry macro and hide manual registration ([#297](https://github.com/ailuracollective/coconsole/issues/297)) ([beee2f7](https://github.com/ailuracollective/coconsole/commit/beee2f7369a99fdc43d874bccd8aa58f6d3acf1f))
* compose generated services declaratively ([#156](https://github.com/ailuracollective/coconsole/issues/156)) ([bac7d67](https://github.com/ailuracollective/coconsole/commit/bac7d67e00abcc42936bbe20fed934a0980b32aa))
* **container:** bind singletons to dyn trait objects ([#163](https://github.com/ailuracollective/coconsole/issues/163)) ([90b7743](https://github.com/ailuracollective/coconsole/commit/90b7743139533c1cc0a28b6ddea47c533e3da07d)), refs [#136](https://github.com/ailuracollective/coconsole/issues/136)
* **container:** coordinate concurrent singleton initialization ([#143](https://github.com/ailuracollective/coconsole/issues/143)) ([#177](https://github.com/ailuracollective/coconsole/issues/177)) ([d38dc14](https://github.com/ailuracollective/coconsole/commit/d38dc14d4cc47687537adacae4d4de4d6dea89f8))
* **container:** detect cross-task singleton cycles with wait edges ([#188](https://github.com/ailuracollective/coconsole/issues/188)) ([7180d59](https://github.com/ailuracollective/coconsole/commit/7180d59eb9b7d10cca5cca9486cbe9c21994c458))
* **container:** detect declared and runtime dependency cycles ([#169](https://github.com/ailuracollective/coconsole/issues/169)) ([6f9372c](https://github.com/ailuracollective/coconsole/commit/6f9372c14d97f777c7fe86d290f404749549696b))
* **container:** explicit service replacement before freeze ([#176](https://github.com/ailuracollective/coconsole/issues/176)) ([78c23f4](https://github.com/ailuracollective/coconsole/commit/78c23f47a519d2a11fd299edc8178462c4b8bddf))
* **container:** recover singleton state from cancellation ([#180](https://github.com/ailuracollective/coconsole/issues/180)) ([d8dab03](https://github.com/ailuracollective/coconsole/commit/d8dab03f6355aa58aa0cf8c95f41cff19366e0bd))
* **container:** release failed singleton attempts for retry ([#144](https://github.com/ailuracollective/coconsole/issues/144)) ([#179](https://github.com/ailuracollective/coconsole/issues/179)) ([c1b56b9](https://github.com/ailuracollective/coconsole/commit/c1b56b98e3acf269d266a892786bb5d68eecdb23))
* **container:** validate dependency graphs before construction ([#166](https://github.com/ailuracollective/coconsole/issues/166)) ([5302e36](https://github.com/ailuracollective/coconsole/commit/5302e36f01738a15b192deecf51611874ac93e7c))
* freeze the service registry before resolution ([#157](https://github.com/ailuracollective/coconsole/issues/157)) ([c95e36a](https://github.com/ailuracollective/coconsole/commit/c95e36aa915cb50506ae9f153a93dec23bd1b25a)), refs [#132](https://github.com/ailuracollective/coconsole/issues/132)
* inject typed services into declarative command handlers ([#178](https://github.com/ailuracollective/coconsole/issues/178)) ([4f261e7](https://github.com/ailuracollective/coconsole/commit/4f261e7ff80dd7241181e0a0b8ce3a6004416a34))
* resolve application-scoped singleton handles ([#159](https://github.com/ailuracollective/coconsole/issues/159)) ([9c15f24](https://github.com/ailuracollective/coconsole/commit/9c15f241f19cf820dc38b83d8bf1bf77e93b693a))
* resolve optional owned and shared services ([#162](https://github.com/ailuracollective/coconsole/issues/162)) ([61e3996](https://github.com/ailuracollective/coconsole/commit/61e39965b4ca480dcce7d83c8ccbd8cb2e0cc914)), refs [#137](https://github.com/ailuracollective/coconsole/issues/137)
* resolve owned transient dependencies ([#158](https://github.com/ailuracollective/coconsole/issues/158)) ([f6fcfc9](https://github.com/ailuracollective/coconsole/commit/f6fcfc9d114a03ba624a9364b10a359cfeb1ecfc))
* validate execution mode against transitive async dependencies ([#250](https://github.com/ailuracollective/coconsole/issues/250)) ([fa857a3](https://github.com/ailuracollective/coconsole/commit/fa857a3b3b4b78c0aaa6dbffb631689a4e5055c4))


### Bug Fixes

* **container:** bound transient resolution depth ([#234](https://github.com/ailuracollective/coconsole/issues/234)) ([f1e2647](https://github.com/ailuracollective/coconsole/commit/f1e2647fc950b82e075ee961c4fa4444b6c05ef6))
* **container:** make singleton cancellation handoff atomic ([#187](https://github.com/ailuracollective/coconsole/issues/187)) ([31b6b12](https://github.com/ailuracollective/coconsole/commit/31b6b12f6865b20134df6d9953b805ea054c15ed))
* **container:** preserve constructor error sources through erasure ([#190](https://github.com/ailuracollective/coconsole/issues/190)) ([e183913](https://github.com/ailuracollective/coconsole/commit/e183913296ce534a7baffe53bd01d4a5bae10bda))
* **container:** propagate typed service dependency resolution errors ([#189](https://github.com/ailuracollective/coconsole/issues/189)) ([511c6e7](https://github.com/ailuracollective/coconsole/commit/511c6e7873d132071eb4306d67c1788bc2ff997a))
* **container:** resolve [#232](https://github.com/ailuracollective/coconsole/issues/232) conflicts with current main ([#239](https://github.com/ailuracollective/coconsole/issues/239)) ([5f6e479](https://github.com/ailuracollective/coconsole/commit/5f6e4791ca7c5924815690984badd8a0bee25fa9))
