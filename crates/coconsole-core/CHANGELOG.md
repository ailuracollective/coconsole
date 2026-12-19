# Changelog

## 0.1.0 (2026-12-19)


### ⚠ BREAKING CHANGES

* **coconsole:** validate custom exit codes at construction ([#54](https://github.com/ailuracollective/coconsole/issues/54))

### Features

* add cooperative cancellation token to execution context ([#286](https://github.com/ailuracollective/coconsole/issues/286)) ([e5e5b8c](https://github.com/ailuracollective/coconsole/commit/e5e5b8c51df9e74ce61deaf062bcf179f3c160bc))
* **coconsole:** facade CommandOutput trait with JSON cap ([#45](https://github.com/ailuracollective/coconsole/issues/45)) ([828edcb](https://github.com/ailuracollective/coconsole/commit/828edcb87cbb9ccdce0e8116fa102c28886c54f5))
* **coconsole:** machine-mode activation and truth table ([#51](https://github.com/ailuracollective/coconsole/issues/51)) ([556282f](https://github.com/ailuracollective/coconsole/commit/556282f66121c3bda8eeee1c2894a1bee850fcf8))
* compose groups and nested subcommands ([#104](https://github.com/ailuracollective/coconsole/issues/104)) ([9b468eb](https://github.com/ailuracollective/coconsole/commit/9b468eb338bdd7ea936b89de6869f38c8b4779da))
* **core:** add planned execution contract primitives ([#320](https://github.com/ailuracollective/coconsole/issues/320)) ([3702286](https://github.com/ailuracollective/coconsole/commit/37022867c32beabc95a08c1c0e3be2534e7bc9a9))
* **core:** apply named option defaults and constraints ([#97](https://github.com/ailuracollective/coconsole/issues/97)) ([1ec8890](https://github.com/ailuracollective/coconsole/commit/1ec88908fa6d3e1169a84e4c0a3b0b30e6a374ea))
* **core:** resolve effective command names and aliases ([#100](https://github.com/ailuracollective/coconsole/issues/100)) ([0075e29](https://github.com/ailuracollective/coconsole/commit/0075e29a304ce3cc505ea6326a04447ba4cc0d80))
* cover cooperative cancellation end to end and document it ([#288](https://github.com/ailuracollective/coconsole/issues/288)) ([d6f8673](https://github.com/ailuracollective/coconsole/commit/d6f86739133ce81a9812796d17166064548a820d))
* expose effective command names and aliases ([#126](https://github.com/ailuracollective/coconsole/issues/126)) ([1333460](https://github.com/ailuracollective/coconsole/commit/13334605a8aedb0e240189f68dd5a936952c93dc)), refs [#117](https://github.com/ailuracollective/coconsole/issues/117)
* **hooks:** define generated lifecycle hook descriptors ([#260](https://github.com/ailuracollective/coconsole/issues/260)) ([5578fe4](https://github.com/ailuracollective/coconsole/commit/5578fe467f03cc395866be74cd7bf6f61333a4ef))
* **macros:** bind typed named options and explicit short flags ([#93](https://github.com/ailuracollective/coconsole/issues/93)) ([eaa67a7](https://github.com/ailuracollective/coconsole/commit/eaa67a7689350d35d9c8f644f5ed8ceec7b2553e))
* **macros:** derive and bind explicit argument groups ([#94](https://github.com/ailuracollective/coconsole/issues/94)) ([bca1cc3](https://github.com/ailuracollective/coconsole/commit/bca1cc3649fc95bc6885f22123b583438897e6ae))
* **macros:** support optional and defaulted value flags ([#230](https://github.com/ailuracollective/coconsole/issues/230)) ([7bcfcdf](https://github.com/ailuracollective/coconsole/commit/7bcfcdf840fa36a1a1c424e73c7a7dfe3e785ac6))
* **metadata:** declare per-argument help text in command signatures ([#257](https://github.com/ailuracollective/coconsole/issues/257)) ([716a4e2](https://github.com/ailuracollective/coconsole/commit/716a4e28f3e2d839dae002e782a730a3152907b1))
* **runtime:** provide an invocation-scoped execution context ([#256](https://github.com/ailuracollective/coconsole/issues/256)) ([d88f396](https://github.com/ailuracollective/coconsole/commit/d88f39655c137cc126588428f4add96ed4ceade4)), refs [#203](https://github.com/ailuracollective/coconsole/issues/203)
* support a standalone declarative root command ([#105](https://github.com/ailuracollective/coconsole/issues/105)) ([c7cbdc4](https://github.com/ailuracollective/coconsole/commit/c7cbdc4498d73b0969113c19e9900a457943386c))
* support repeatable value flags (Stage 03.20) ([#302](https://github.com/ailuracollective/coconsole/issues/302)) ([f30a5a2](https://github.com/ailuracollective/coconsole/commit/f30a5a2cda930a9b682edd79b88b216d52ae7ac6))
* validate global options across command scopes ([#106](https://github.com/ailuracollective/coconsole/issues/106)) ([020d7b5](https://github.com/ailuracollective/coconsole/commit/020d7b5b26d8d2ff255350a12e7ed84ceff92dbf)), refs [#58](https://github.com/ailuracollective/coconsole/issues/58)


### Bug Fixes

* **coconsole:** validate custom exit codes at construction ([#54](https://github.com/ailuracollective/coconsole/issues/54)) ([53efcc1](https://github.com/ailuracollective/coconsole/commit/53efcc19d5bdaa73a4ea4f6e4f03466c4342c592))
* preserve primary failures and report hook finalization errors ([#268](https://github.com/ailuracollective/coconsole/issues/268)) ([1e553a7](https://github.com/ailuracollective/coconsole/commit/1e553a7314e4e78ffd3633f5b11f7aafa2dcde8e))


### Performance Improvements

* **core:** reuse inherited collision index and stop at the first hit ([bd9987e](https://github.com/ailuracollective/coconsole/commit/bd9987eae9f9dcd582f6ac1c56795ff14e239b93))
