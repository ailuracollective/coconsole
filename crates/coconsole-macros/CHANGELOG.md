# Changelog

## 0.1.0 (2026-12-19)


### ⚠ BREAKING CHANGES

* **coconsole:** Console facade (handler-injectable) ([#38](https://github.com/ailuracollective/coconsole/issues/38))

### Features

* add console entry macro and hide manual registration ([#297](https://github.com/ailuracollective/coconsole/issues/297)) ([beee2f7](https://github.com/ailuracollective/coconsole/commit/beee2f7369a99fdc43d874bccd8aa58f6d3acf1f))
* **coconsole:** Console facade (handler-injectable) ([#38](https://github.com/ailuracollective/coconsole/issues/38)) ([570a8ef](https://github.com/ailuracollective/coconsole/commit/570a8efcb2bb682fa2d5d745157ab65c6f35afb0))
* **coconsole:** emit NativeValue preservation from derive ([#79](https://github.com/ailuracollective/coconsole/issues/79)) ([620ed18](https://github.com/ailuracollective/coconsole/commit/620ed18409258dab57a89a60d290f62197615a54))
* **coconsole:** facade CommandOutput trait with JSON cap ([#45](https://github.com/ailuracollective/coconsole/issues/45)) ([828edcb](https://github.com/ailuracollective/coconsole/commit/828edcb87cbb9ccdce0e8116fa102c28886c54f5))
* **coconsole:** machine-mode activation and truth table ([#51](https://github.com/ailuracollective/coconsole/issues/51)) ([556282f](https://github.com/ailuracollective/coconsole/commit/556282f66121c3bda8eeee1c2894a1bee850fcf8))
* **coconsole:** output failure handling per stream and platform ([#56](https://github.com/ailuracollective/coconsole/issues/56)) ([f1f6339](https://github.com/ailuracollective/coconsole/commit/f1f6339902b164bbc1ab8edb411242e350a2c827))
* **coconsole:** unconditional CommandOutput derive ([#49](https://github.com/ailuracollective/coconsole/issues/49)) ([22ee5ad](https://github.com/ailuracollective/coconsole/commit/22ee5ad29e957d27867b16313a623dd548bcf97a))
* compose generated services declaratively ([#156](https://github.com/ailuracollective/coconsole/issues/156)) ([bac7d67](https://github.com/ailuracollective/coconsole/commit/bac7d67e00abcc42936bbe20fed934a0980b32aa))
* **config:** derive Config declaration surface with #[config(...)] ([#106](https://github.com/ailuracollective/coconsole/issues/106)) ([fe3db43](https://github.com/ailuracollective/coconsole/commit/fe3db430c21319a0f80f9816d6cf6e4fc2dd7c0c))
* **console:** compose explicit commands (03.10) ([#101](https://github.com/ailuracollective/coconsole/issues/101)) ([61fb181](https://github.com/ailuracollective/coconsole/commit/61fb18161b23ed8cc9cce39e21b13c10dba38389))
* **container:** bind singletons to dyn trait objects ([#163](https://github.com/ailuracollective/coconsole/issues/163)) ([90b7743](https://github.com/ailuracollective/coconsole/commit/90b7743139533c1cc0a28b6ddea47c533e3da07d)), refs [#136](https://github.com/ailuracollective/coconsole/issues/136)
* cover cooperative cancellation end to end and document it ([#288](https://github.com/ailuracollective/coconsole/issues/288)) ([d6f8673](https://github.com/ailuracollective/coconsole/commit/d6f86739133ce81a9812796d17166064548a820d))
* declare application-wide global flags ([#127](https://github.com/ailuracollective/coconsole/issues/127)) ([5ae5ed3](https://github.com/ailuracollective/coconsole/commit/5ae5ed383078ed392961d4630199c69ca64c15fb)), refs [#118](https://github.com/ailuracollective/coconsole/issues/118)
* execute generated synchronous command descriptors ([#113](https://github.com/ailuracollective/coconsole/issues/113)) ([9de96dd](https://github.com/ailuracollective/coconsole/commit/9de96dd4f186471d959a7410c2a630bf08b8b770)), refs [#111](https://github.com/ailuracollective/coconsole/issues/111)
* expose effective command names and aliases ([#126](https://github.com/ailuracollective/coconsole/issues/126)) ([1333460](https://github.com/ailuracollective/coconsole/commit/13334605a8aedb0e240189f68dd5a936952c93dc)), refs [#117](https://github.com/ailuracollective/coconsole/issues/117)
* generate singleton service declarations ([#153](https://github.com/ailuracollective/coconsole/issues/153)) ([aa8c838](https://github.com/ailuracollective/coconsole/commit/aa8c838f17c82964ddb3c7c854937c579efe6f0e))
* **hooks:** define generated lifecycle hook descriptors ([#260](https://github.com/ailuracollective/coconsole/issues/260)) ([5578fe4](https://github.com/ailuracollective/coconsole/commit/5578fe467f03cc395866be74cd7bf6f61333a4ef))
* **hooks:** generate adapters for annotated lifecycle hooks ([#263](https://github.com/ailuracollective/coconsole/issues/263)) ([3c5d1e1](https://github.com/ailuracollective/coconsole/commit/3c5d1e10e509fb9f3a7b1263dd9f77cf45a55845))
* **hooks:** run before hooks in registration order ([#264](https://github.com/ailuracollective/coconsole/issues/264)) ([8beeeea](https://github.com/ailuracollective/coconsole/commit/8beeeea77e0dd9fbcf65124b1c2ccb1e92614616))
* inject typed services into declarative command handlers ([#178](https://github.com/ailuracollective/coconsole/issues/178)) ([4f261e7](https://github.com/ailuracollective/coconsole/commit/4f261e7ff80dd7241181e0a0b8ce3a6004416a34))
* **macros:** bind typed named options and explicit short flags ([#93](https://github.com/ailuracollective/coconsole/issues/93)) ([eaa67a7](https://github.com/ailuracollective/coconsole/commit/eaa67a7689350d35d9c8f644f5ed8ceec7b2553e))
* **macros:** bind typed positional command arguments ([#92](https://github.com/ailuracollective/coconsole/issues/92)) ([933248d](https://github.com/ailuracollective/coconsole/commit/933248d37a214430f2df6708d929520fa030c9ca))
* **macros:** derive and bind explicit argument groups ([#94](https://github.com/ailuracollective/coconsole/issues/94)) ([bca1cc3](https://github.com/ailuracollective/coconsole/commit/bca1cc3649fc95bc6885f22123b583438897e6ae))
* **macros:** expose the declarative command attribute ([#91](https://github.com/ailuracollective/coconsole/issues/91)) ([2f682b2](https://github.com/ailuracollective/coconsole/commit/2f682b2de41d38b85e9aed3a04f5eacbb58ac383))
* **macros:** generate register_all from containers ([#296](https://github.com/ailuracollective/coconsole/issues/296)) ([cd08865](https://github.com/ailuracollective/coconsole/commit/cd08865387341c10767620cb9a825f053075798e))
* **macros:** generate transient service declarations ([#149](https://github.com/ailuracollective/coconsole/issues/149)) ([5d020ec](https://github.com/ailuracollective/coconsole/commit/5d020ecbc4732ee9949049ecbaf5fb666037d1c4))
* **macros:** project flag conflicts and requires rules through #[flag] ([#228](https://github.com/ailuracollective/coconsole/issues/228)) ([b031006](https://github.com/ailuracollective/coconsole/commit/b031006802033b61165c63e5934a6802964ba2ad))
* **macros:** support optional and defaulted value flags ([#230](https://github.com/ailuracollective/coconsole/issues/230)) ([7bcfcdf](https://github.com/ailuracollective/coconsole/commit/7bcfcdf840fa36a1a1c424e73c7a7dfe3e785ac6))
* **metadata:** declare per-argument help text in command signatures ([#257](https://github.com/ailuracollective/coconsole/issues/257)) ([716a4e2](https://github.com/ailuracollective/coconsole/commit/716a4e28f3e2d839dae002e782a730a3152907b1))
* resolve owned transient dependencies ([#158](https://github.com/ailuracollective/coconsole/issues/158)) ([f6fcfc9](https://github.com/ailuracollective/coconsole/commit/f6fcfc9d114a03ba624a9364b10a359cfeb1ecfc))
* support repeatable value flags (Stage 03.20) ([#302](https://github.com/ailuracollective/coconsole/issues/302)) ([f30a5a2](https://github.com/ailuracollective/coconsole/commit/f30a5a2cda930a9b682edd79b88b216d52ae7ac6))
* symmetrize composed tokio_multithread setters ([#330](https://github.com/ailuracollective/coconsole/issues/330)) ([72bd551](https://github.com/ailuracollective/coconsole/commit/72bd55142ecaa61b26a11279863d259e2d64698b))
* thread cancellation token through dispatch and adapters ([#287](https://github.com/ailuracollective/coconsole/issues/287)) ([fa08f93](https://github.com/ailuracollective/coconsole/commit/fa08f9351d04cf732e79829be4f417f7f1ae2d45))
* validate execution mode against transitive async dependencies ([#250](https://github.com/ailuracollective/coconsole/issues/250)) ([fa857a3](https://github.com/ailuracollective/coconsole/commit/fa857a3b3b4b78c0aaa6dbffb631689a4e5055c4))


### Bug Fixes

* **coconsole-macros:** follow handler visibility in generated typed accessor ([#77](https://github.com/ailuracollective/coconsole/issues/77)) ([21765ef](https://github.com/ailuracollective/coconsole/commit/21765ef341a386829718974d1db39120ed73e63a))
* **coconsole:** preserve typed native returns to output ([#46](https://github.com/ailuracollective/coconsole/issues/46)) ([1815cc6](https://github.com/ailuracollective/coconsole/commit/1815cc6ef5c5679113555901aacbae44a5b363ca))
* **container:** preserve constructor error sources through erasure ([#190](https://github.com/ailuracollective/coconsole/issues/190)) ([e183913](https://github.com/ailuracollective/coconsole/commit/e183913296ce534a7baffe53bd01d4a5bae10bda))
* **container:** propagate typed service dependency resolution errors ([#189](https://github.com/ailuracollective/coconsole/issues/189)) ([511c6e7](https://github.com/ailuracollective/coconsole/commit/511c6e7873d132071eb4306d67c1788bc2ff997a))
* **container:** resolve [#232](https://github.com/ailuracollective/coconsole/issues/232) conflicts with current main ([#239](https://github.com/ailuracollective/coconsole/issues/239)) ([5f6e479](https://github.com/ailuracollective/coconsole/commit/5f6e4791ca7c5924815690984badd8a0bee25fa9))
* **macros:** require derived descriptors for argument groups ([#103](https://github.com/ailuracollective/coconsole/issues/103)) ([e35b3f0](https://github.com/ailuracollective/coconsole/commit/e35b3f025a73ebaf5e437ebbd95cb1cef6b94434))
* reject unsupported native returns before invocation ([#123](https://github.com/ailuracollective/coconsole/issues/123)) ([0862aad](https://github.com/ailuracollective/coconsole/commit/0862aadec1bc8fbeb0466cada585e6cee4f5fe71)), refs [#119](https://github.com/ailuracollective/coconsole/issues/119)
