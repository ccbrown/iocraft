# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.9.7](https://github.com/ccbrown/iocraft/compare/iocraft-v0.9.6...iocraft-v0.9.7) - 2026-12-08

### Added

- *(render)* expose the visible component rectangle ([#354](https://github.com/ccbrown/iocraft/pull/354))
- *(element)* measure layout without drawing ([#348](https://github.com/ccbrown/iocraft/pull/348))
- support async terminal suspension ([#345](https://github.com/ccbrown/iocraft/pull/345))
- expose terminal focus events ([#338](https://github.com/ccbrown/iocraft/pull/338))
- make `SystemContext` clonable ([#343](https://github.com/ccbrown/iocraft/pull/343))

### Fixed

- *(render)* prevent overflow in nested component coordinates ([#349](https://github.com/ccbrown/iocraft/pull/349))
- *(scroll-view)* preserve children across auto-scroll transitions ([#342](https://github.com/ccbrown/iocraft/pull/342))
- *(text-input)* render large buffers through a bounded viewport ([#255](https://github.com/ccbrown/iocraft/pull/255))
- *(canvas)* clear links when an overlay erases text ([#337](https://github.com/ccbrown/iocraft/pull/337))
- *(scroll-view)* route wheel events to the view under the pointer ([#324](https://github.com/ccbrown/iocraft/pull/324))
- *(hooks)* wake async handlers outside the task queue lock ([#335](https://github.com/ccbrown/iocraft/pull/335))
- *(mixed-text)* align wrapped lines after trimming spaces ([#334](https://github.com/ccbrown/iocraft/pull/334))
- *(canvas)* omit wide characters cut by a text crop ([#331](https://github.com/ccbrown/iocraft/pull/331))
- *(terminal)* wake event subscribers outside the queue lock ([#333](https://github.com/ccbrown/iocraft/pull/333))
- *(scroll-view)* scroll relative to the visible tail ([#323](https://github.com/ccbrown/iocraft/pull/323))
- *(checkbox)* keep the label when reusing the element ([#330](https://github.com/ccbrown/iocraft/pull/330))
- *(scroll-view)* keep static children across redraws ([#326](https://github.com/ccbrown/iocraft/pull/326))
- *(button)* do not activate on keyboard shortcuts ([#322](https://github.com/ccbrown/iocraft/pull/322))
- *(canvas)* keep text styles when NO_COLOR is set ([#320](https://github.com/ccbrown/iocraft/pull/320))

### Other

- release ([#329](https://github.com/ccbrown/iocraft/pull/329))
- *(scroll-view)* skip redundant writes for clamped input ([#352](https://github.com/ccbrown/iocraft/pull/352))
- *(hooks)* skip duplicate terminal sizes ([#351](https://github.com/ccbrown/iocraft/pull/351))
- clippy warning cleanup ([#344](https://github.com/ccbrown/iocraft/pull/344))
- avoid invalidating unchanged layouts ([#339](https://github.com/ccbrown/iocraft/pull/339))
- add Criterion rendering benchmarks ([#340](https://github.com/ccbrown/iocraft/pull/340))
- *(backend)* show how to replace crossterm ([#336](https://github.com/ccbrown/iocraft/pull/336))

## [0.9.7](https://github.com/ccbrown/iocraft/compare/iocraft-v0.9.6...iocraft-v0.9.7) - 2026-12-08

### Added

- *(render)* expose the visible component rectangle ([#354](https://github.com/ccbrown/iocraft/pull/354))
- *(element)* measure layout without drawing ([#348](https://github.com/ccbrown/iocraft/pull/348))
- support async terminal suspension ([#345](https://github.com/ccbrown/iocraft/pull/345))
- expose terminal focus events ([#338](https://github.com/ccbrown/iocraft/pull/338))
- make `SystemContext` clonable ([#343](https://github.com/ccbrown/iocraft/pull/343))

### Fixed

- *(render)* prevent overflow in nested component coordinates ([#349](https://github.com/ccbrown/iocraft/pull/349))
- *(scroll-view)* preserve children across auto-scroll transitions ([#342](https://github.com/ccbrown/iocraft/pull/342))
- *(text-input)* render large buffers through a bounded viewport ([#255](https://github.com/ccbrown/iocraft/pull/255))
- *(canvas)* clear links when an overlay erases text ([#337](https://github.com/ccbrown/iocraft/pull/337))
- *(scroll-view)* route wheel events to the view under the pointer ([#324](https://github.com/ccbrown/iocraft/pull/324))
- *(hooks)* wake async handlers outside the task queue lock ([#335](https://github.com/ccbrown/iocraft/pull/335))
- *(mixed-text)* align wrapped lines after trimming spaces ([#334](https://github.com/ccbrown/iocraft/pull/334))
- *(canvas)* omit wide characters cut by a text crop ([#331](https://github.com/ccbrown/iocraft/pull/331))
- *(terminal)* wake event subscribers outside the queue lock ([#333](https://github.com/ccbrown/iocraft/pull/333))
- *(scroll-view)* scroll relative to the visible tail ([#323](https://github.com/ccbrown/iocraft/pull/323))
- *(checkbox)* keep the label when reusing the element ([#330](https://github.com/ccbrown/iocraft/pull/330))
- *(scroll-view)* keep static children across redraws ([#326](https://github.com/ccbrown/iocraft/pull/326))
- *(button)* do not activate on keyboard shortcuts ([#322](https://github.com/ccbrown/iocraft/pull/322))
- *(canvas)* keep text styles when NO_COLOR is set ([#320](https://github.com/ccbrown/iocraft/pull/320))

### Other

- *(scroll-view)* skip redundant writes for clamped input ([#352](https://github.com/ccbrown/iocraft/pull/352))
- *(hooks)* skip duplicate terminal sizes ([#351](https://github.com/ccbrown/iocraft/pull/351))
- clippy warning cleanup ([#344](https://github.com/ccbrown/iocraft/pull/344))
- avoid invalidating unchanged layouts ([#339](https://github.com/ccbrown/iocraft/pull/339))
- add Criterion rendering benchmarks ([#340](https://github.com/ccbrown/iocraft/pull/340))
- *(backend)* show how to replace crossterm ([#336](https://github.com/ccbrown/iocraft/pull/336))

## [0.9.6](https://github.com/ccbrown/iocraft/compare/iocraft-v0.9.5...iocraft-v0.9.6) - 2026-11-24

### Added

- allow event handlers to return values ([#316](https://github.com/ccbrown/iocraft/pull/316))

### Fixed

- render loop input waker ([#328](https://github.com/ccbrown/iocraft/pull/328))
- *(text-input)* leave system shortcut keys out of the value ([#325](https://github.com/ccbrown/iocraft/pull/325))

### Other

- *(mixed-text)* avoid copying spans without ANSI escapes ([#319](https://github.com/ccbrown/iocraft/pull/319))

## [0.9.5](https://github.com/ccbrown/iocraft/compare/iocraft-v0.9.4...iocraft-v0.9.5) - 2026-11-09

### Fixed

- restore pre-0.2.5 prop initialization behavior ([#314](https://github.com/ccbrown/iocraft/pull/314))

### Other

- This release resolves a breaking change that was unintentionally introduced in 0.2.5 ([#313](https://github.com/ccbrown/iocraft/issues/313)). Prop structs that have no required fields now once again require `Default` to be implemented, and will see field values using that implementation. If you encounter a compile error due to this change, simply derive `Default` on your struct to fix it.

## [0.9.4](https://github.com/ccbrown/iocraft/compare/iocraft-v0.9.3...iocraft-v0.9.4) - 2026-11-02

### Added

- allow non-Clone handler payloads ([#297](https://github.com/ccbrown/iocraft/pull/297))

### Fixed

- input poll ([#311](https://github.com/ccbrown/iocraft/pull/311))
- *(text-input)* preserve graphemes and wrapped-row boundaries ([#267](https://github.com/ccbrown/iocraft/pull/267))
- keep fullscreen diffs from writing below a shrunken terminal ([#310](https://github.com/ccbrown/iocraft/pull/310))
- keep Canvas clipping, extracted text and link targets safe ([#293](https://github.com/ccbrown/iocraft/pull/293))
- keep large layout dimensions intact when clipping children ([#277](https://github.com/ccbrown/iocraft/pull/277))
- *(scroll-view)* clamp extreme relative scrolls ([#308](https://github.com/ccbrown/iocraft/pull/308))
- keep local mouse coordinates out of i16 arithmetic ([#275](https://github.com/ccbrown/iocraft/pull/275))
- *(text-input)* restore auto-grow layout after toggling it back on ([#266](https://github.com/ccbrown/iocraft/pull/266))
- *(hooks)* poll async handlers outside the queue lock ([#263](https://github.com/ccbrown/iocraft/pull/263))
- release setter locks before dropping replaced values ([#299](https://github.com/ccbrown/iocraft/pull/299))
- let output callbacks log without deadlocking ([#279](https://github.com/ccbrown/iocraft/pull/279))
- Ignore local mouse events outside ancestor clipping ([#276](https://github.com/ccbrown/iocraft/pull/276))
- *(canvas)* clear bold and faint when switching text weight ([#259](https://github.com/ccbrown/iocraft/pull/259))
- keep leading blank rows when wrapping Text ([#271](https://github.com/ccbrown/iocraft/pull/271))
- keep secondary clicks from activating buttons ([#295](https://github.com/ccbrown/iocraft/pull/295))
- *(text)* keep grapheme clusters intact when painting and wrapping ([#264](https://github.com/ccbrown/iocraft/pull/264))
- report errors when a frame fails to finish ([#281](https://github.com/ccbrown/iocraft/pull/281))
- alignment with leading Unicode whitespace ([#270](https://github.com/ccbrown/iocraft/pull/270))
- *(hooks)* cancel async tasks even when their handler is retained ([#256](https://github.com/ccbrown/iocraft/pull/256))
- *(text-input)* clamp requested cursors to UTF-8 boundaries ([#252](https://github.com/ccbrown/iocraft/pull/252))
- *(canvas)* skip continuation cells when extracting wide text ([#249](https://github.com/ccbrown/iocraft/pull/249))

### Other

- clean up ai comments and add guidance ([#306](https://github.com/ccbrown/iocraft/pull/306))
- reuse Text measurement across style-only redraws ([#287](https://github.com/ccbrown/iocraft/pull/287))
- Release the state write borrow before waking its consumer ([#294](https://github.com/ccbrown/iocraft/pull/294))

## [0.9.3](https://github.com/ccbrown/iocraft/compare/iocraft-v0.9.2...iocraft-v0.9.3) - 2026-10-14

### Fixed

- partial overwrites of wide characters in canvas ([#246](https://github.com/ccbrown/iocraft/pull/246))

## [0.9.2](https://github.com/ccbrown/iocraft/compare/iocraft-v0.9.1...iocraft-v0.9.2) - 2026-10-09

### Added

- add serde support for types ported from crossterm ([#235](https://github.com/ccbrown/iocraft/pull/235))
- support required component properties ([#228](https://github.com/ccbrown/iocraft/pull/228))

### Fixed

- *(canvas)* clip complete character groups at original coordinates ([#241](https://github.com/ccbrown/iocraft/pull/241))
- *(canvas)* emit a blank base for zero-width character groups ([#242](https://github.com/ccbrown/iocraft/pull/242))
- *(text-input)* normalize single-line bracketed paste ([#243](https://github.com/ccbrown/iocraft/pull/243))
- *(button)* reject extra children instead of dropping them ([#236](https://github.com/ccbrown/iocraft/pull/236))
- *(text_input)* don't drop AltGr characters on Windows ([#233](https://github.com/ccbrown/iocraft/pull/233))

### Other

- cover merged Hooks, VS16 and paste regressions ([#244](https://github.com/ccbrown/iocraft/pull/244))
- Bracketed paste ([#231](https://github.com/ccbrown/iocraft/pull/231))
- clean up / add missing notes to changelog

### Added

- *(terminal)* support opt-in bracketed paste events in raw mode.
- add optional `serde` feature implementing `Serialize`/`Deserialize` for `Color`, `KeyCode`, `MediaKeyCode`, `ModifierKeyCode`, `KeyModifiers`, `KeyEventKind`, `MouseButton`, and `MouseEventKind`, using the same representation as crossterm's `serde` feature.

### Fixed

- `Button` now rejects multiple children with an explanatory panic instead of silently dropping all but the first child. Wrap multiple elements in a `View` to choose their layout.

## [0.9.1](https://github.com/ccbrown/iocraft/compare/iocraft-v0.9.0...iocraft-v0.9.1) - 2026-09-04

### Other

- fix warnings and merge conflict

## [0.9.0](https://github.com/ccbrown/iocraft/compare/iocraft-v0.8.5...iocraft-v0.9.0) - 2026-09-04

### Added

- *(iocraft)* add checkbox component ([#229](https://github.com/ccbrown/iocraft/pull/229))

### Changed

- *(terminal)* [**breaking**] add TerminalBackend trait, decouple from crossterm ([#210](https://github.com/ccbrown/iocraft/pull/210))
- `Color`, `KeyCode`, `KeyModifiers`, `KeyEventKind`, `MouseEventKind`, and `MouseButton` are now iocraft-owned types (in `crate::color`/`crate::event`) re-exported from the crate root, rather than re-exports of the crossterm types. `From` conversions to/from the crossterm equivalents are provided when the `crossterm` feature is enabled. Code that fed these directly into crossterm APIs now needs an explicit `.into()`.
- `ElementExt::write_to_raw_fd` has been renamed to `write_to_fd` and now takes `F: AsFd` instead of `F: AsRawFd`.

### Removed

- `KeyEventState` is no longer re-exported. iocraft's `KeyEvent` never carried a `state` field, so the type was unused; import it from `crossterm` directly if needed.

## [0.8.5](https://github.com/ccbrown/iocraft/compare/iocraft-v0.8.4...iocraft-v0.8.5) - 2026-08-13

### Added

- add auto_grow prop to TextInput for content-driven height ([#225](https://github.com/ccbrown/iocraft/pull/225))
- *(iocraft)* support OSC 8 hyperlinks in the canvas ([#216](https://github.com/ccbrown/iocraft/pull/216))

### Fixed

- check should_exit after select in terminal_render_loop ([#226](https://github.com/ccbrown/iocraft/pull/226))
- set max width to enable full width layout ([#223](https://github.com/ccbrown/iocraft/pull/223))
- don't consider empty rows equal to non-existent rows ([#222](https://github.com/ccbrown/iocraft/pull/222))
- *(scroll-view)* preserve auto-scroll state on no-op input ([#220](https://github.com/ccbrown/iocraft/pull/220))
- propagate terminal input errors ([#218](https://github.com/ccbrown/iocraft/pull/218))
- *(iocraft)* correct CSI final byte class and strip DCS/APC/PM sequences ([#214](https://github.com/ccbrown/iocraft/pull/214))

### Other

- Implement Hyperlinks in Text and MixedText ([#224](https://github.com/ccbrown/iocraft/pull/224))

## [0.8.4](https://github.com/ccbrown/iocraft/compare/iocraft-v0.8.3...iocraft-v0.8.4) - 2026-07-13

### Added

- *(TextInput)* add weight/underline/italic/invert style props ([#209](https://github.com/ccbrown/iocraft/pull/209))

### Fixed

- *(text_input)* preserve cursor after Unicode insertion ([#212](https://github.com/ccbrown/iocraft/pull/212))
- probe keyboard enhancement support before the first synchronized update ([#211](https://github.com/ccbrown/iocraft/pull/211))
- *(text_input)* scroll offset not recalculated when deleting in fixed width inputs ([#207](https://github.com/ccbrown/iocraft/pull/207))
- *(use_output)* corruption during async delays and stderr.print() not flushing ([#205](https://github.com/ccbrown/iocraft/pull/205))

## [0.8.3](https://github.com/ccbrown/iocraft/compare/iocraft-v0.8.2...iocraft-v0.8.3) - 2026-05-09

### Added

- add row-level diff rendering  ([#179](https://github.com/ccbrown/iocraft/pull/179))

### Fixed

- clear fullscreen terminal on resize ([#200](https://github.com/ccbrown/iocraft/pull/200))

## [0.8.2](https://github.com/ccbrown/iocraft/compare/iocraft-v0.8.1...iocraft-v0.8.2) - 2026-04-28

### Added

- add inverted text style ([#196](https://github.com/ccbrown/iocraft/pull/196))

### Fixed

- enable doc_cfg for docs generation

## [0.8.1](https://github.com/ccbrown/iocraft/compare/iocraft-v0.8.0...iocraft-v0.8.1) - 2026-04-18

### Added

- re-export taffy crate for user convenience ([#191](https://github.com/ccbrown/iocraft/pull/191))
- add public read access to cell content ([#186](https://github.com/ccbrown/iocraft/pull/186))
- strip ANSI escape codes for Text and MixedText ([#185](https://github.com/ccbrown/iocraft/pull/185))
- Add Home/End and Ctrl+A/E key bindings for TextInput ([#182](https://github.com/ccbrown/iocraft/pull/182))

### Fixed

- correctly overflow center/right+nowrap text ([#193](https://github.com/ccbrown/iocraft/pull/193))

### Other

- remove temporary type alias
- update rust, fix new clippy warnings ([#181](https://github.com/ccbrown/iocraft/pull/181))

## [0.8.0](https://github.com/ccbrown/iocraft/compare/iocraft-v0.7.18...iocraft-v0.8.0) - 2026-03-06

### Added

- allow configuring render output and stdout/stderr handles ([#157](https://github.com/ccbrown/iocraft/pull/157))
- add keyboard_scroll prop and expose auto scroll state ([#175](https://github.com/ccbrown/iocraft/pull/175))
- Add UseComponentRect ([#145](https://github.com/ccbrown/iocraft/pull/145))

### Fixed

- use i32 for use_component_rect to prevent overflow ([#176](https://github.com/ccbrown/iocraft/pull/176))

### Other

- *(deps)* bump crossterm to 0.29.0 ([#178](https://github.com/ccbrown/iocraft/pull/178))
- document use_component_rect caveat, simplify api ([#174](https://github.com/ccbrown/iocraft/pull/174))
- Scrolling component ([#170](https://github.com/ccbrown/iocraft/pull/170))

## [0.7.18](https://github.com/ccbrown/iocraft/compare/iocraft-v0.7.17...iocraft-v0.7.18) - 2026-02-17

### Added

- add disable_mouse_capture() to fullscreen render loop ([#161](https://github.com/ccbrown/iocraft/pull/161))

### Fixed

- clean visible terminal in addition to scrollback to avoid leaving behind artifacts ([#164](https://github.com/ccbrown/iocraft/pull/164))
- eliminate extra blank line in inline render mode ([#162](https://github.com/ccbrown/iocraft/pull/162))

## [0.7.17](https://github.com/ccbrown/iocraft/compare/iocraft-v0.7.16...iocraft-v0.7.17) - 2026-01-20

### Other

- eliminate any_key dependency ([#154](https://github.com/ccbrown/iocraft/pull/154))

## [0.7.16](https://github.com/ccbrown/iocraft/compare/iocraft-v0.7.15...iocraft-v0.7.16) - 2025-11-30

### Fixed

- make render_loop Send again ([#151](https://github.com/ccbrown/iocraft/pull/151))

## [0.7.15](https://github.com/ccbrown/iocraft/compare/iocraft-v0.7.14...iocraft-v0.7.15) - 2025-11-02

### Added

- allow disabling ctrl-c handling ([#149](https://github.com/ccbrown/iocraft/pull/149))
- add clonable immutable Handler ([#146](https://github.com/ccbrown/iocraft/pull/146))

### Fixed

- make fullscreen() future return type more specific

## [0.7.14](https://github.com/ccbrown/iocraft/compare/iocraft-v0.7.13...iocraft-v0.7.14) - 2025-10-08

### Fixed

- avoid bg color overflowing at eol ([#143](https://github.com/ccbrown/iocraft/pull/143))
- End synchronized update on StdTerminal drop ([#140](https://github.com/ccbrown/iocraft/pull/140))

## [0.7.13](https://github.com/ccbrown/iocraft/compare/iocraft-v0.7.12...iocraft-v0.7.13) - 2025-09-28

### Added

- use_ref, use_effect, and imperative TextInput control ([#136](https://github.com/ccbrown/iocraft/pull/136))
- additional state convenience methods

### Fixed

- underflow under certain absolute positioning circumstances ([#138](https://github.com/ccbrown/iocraft/pull/138))

## [0.7.12](https://github.com/ccbrown/iocraft/compare/iocraft-v0.7.11...iocraft-v0.7.12) - 2025-09-20

### Fixed

- purge terminal on vertical overflow ([#134](https://github.com/ccbrown/iocraft/pull/134))
- make TextInput ignore modified keys ([#132](https://github.com/ccbrown/iocraft/pull/132))

## [0.7.11](https://github.com/ccbrown/iocraft/compare/iocraft-v0.7.10...iocraft-v0.7.11) - 2025-08-20

### Added

- automatically append newline as needed for use_output ([#124](https://github.com/ccbrown/iocraft/pull/124))
- add `print` methods for stdout without newlines ([#122](https://github.com/ccbrown/iocraft/pull/122))

## [0.7.10](https://github.com/ccbrown/iocraft/compare/iocraft-v0.7.9...iocraft-v0.7.10) - 2025-06-20

### Fixed

- TextInput initial value scroll offset ([#105](https://github.com/ccbrown/iocraft/pull/105))

## [0.7.9](https://github.com/ccbrown/iocraft/compare/iocraft-v0.7.8...iocraft-v0.7.9) - 2025-05-07

### Fixed

- add gnome to list of bad vs16 terminals ([#101](https://github.com/ccbrown/iocraft/pull/101))

## [0.7.8](https://github.com/ccbrown/iocraft/compare/iocraft-v0.7.7...iocraft-v0.7.8) - 2025-04-29

### Added

- add fragment component and use_const hook ([#98](https://github.com/ccbrown/iocraft/pull/98))

## [0.7.7](https://github.com/ccbrown/iocraft/compare/iocraft-v0.7.6...iocraft-v0.7.7) - 2025-04-25

### Fixed

- don't let multiline input scroll horizontally ([#96](https://github.com/ccbrown/iocraft/pull/96))

### Other

- rewrite text input, add cursor and multiline support ([#92](https://github.com/ccbrown/iocraft/pull/92))
- implement text wrapping to be more robust for advanced cases ([#95](https://github.com/ccbrown/iocraft/pull/95))
- fix doc typo
- add UseMemo hook ([#93](https://github.com/ccbrown/iocraft/pull/93))

## [0.7.6](https://github.com/ccbrown/iocraft/compare/iocraft-v0.7.5...iocraft-v0.7.6) - 2025-04-04

### Other

- fix UseAsyncHandler docs typo

## [0.7.5](https://github.com/ccbrown/iocraft/compare/iocraft-v0.7.4...iocraft-v0.7.5) - 2025-04-03

### Fixed

- allow use_terminal_events handlers to mutate

### Other

- lint fix

## [0.7.4](https://github.com/ccbrown/iocraft/compare/iocraft-v0.7.3...iocraft-v0.7.4) - 2025-03-27

### Fixed

- don't erase last col for fullscreen tuis ([#84](https://github.com/ccbrown/iocraft/pull/84))

## [0.7.3](https://github.com/ccbrown/iocraft/compare/iocraft-v0.7.2...iocraft-v0.7.3) - 2025-03-26

### Added

- add italic text ([#82](https://github.com/ccbrown/iocraft/pull/82))

### Fixed

- don't underline leading whitespace center/right aligned text ([#81](https://github.com/ccbrown/iocraft/pull/81))

### Other

- add MixedText component ([#79](https://github.com/ccbrown/iocraft/pull/79))

## [0.7.2](https://github.com/ccbrown/iocraft/compare/iocraft-v0.7.1...iocraft-v0.7.2) - 2025-03-20

### Fixed

- don't error if keyboard enhancement check times out

## [0.7.1](https://github.com/ccbrown/iocraft/compare/iocraft-v0.7.0...iocraft-v0.7.1) - 2025-03-18

### Other

- Fix for overflow when scrolling out of bounds. ([#72](https://github.com/ccbrown/iocraft/pull/72))

## [0.7.0](https://github.com/ccbrown/iocraft/compare/iocraft-v0.6.4...iocraft-v0.7.0) - 2025-03-15

### Added

- fully implement overflow property, add scrolling example ([#70](https://github.com/ccbrown/iocraft/pull/70))

### Fixed

- negative top/left positions

### Other

- polish up docs regarding key prop ([#66](https://github.com/ccbrown/iocraft/pull/66))

## [0.6.4](https://github.com/ccbrown/iocraft/compare/iocraft-v0.6.3...iocraft-v0.6.4) - 2025-02-19

### Other

- re-arrange element macro docs to work around docs.rs bug

## [0.6.3](https://github.com/ccbrown/iocraft/compare/iocraft-v0.6.2...iocraft-v0.6.3) - 2025-02-19

### Fixed

- make properties named "key" a compile-time error

## [0.6.2](https://github.com/ccbrown/iocraft/compare/iocraft-v0.6.1...iocraft-v0.6.2) - 2025-01-20

### Fixed

- move reset to before the final newline

## [0.6.1](https://github.com/ccbrown/iocraft/compare/iocraft-v0.6.0...iocraft-v0.6.1) - 2025-01-08

### Fixed

- check if stdin is terminal (#59)

## [0.6.0](https://github.com/ccbrown/iocraft/compare/iocraft-v0.5.3...iocraft-v0.6.0) - 2024-12-30

### Added

- [**breaking**] rename `Box` to `View` to avoid conflict (#56)

## [0.5.3](https://github.com/ccbrown/iocraft/compare/iocraft-v0.5.2...iocraft-v0.5.3) - 2024-12-28

### Fixed

- eliminate undesired impact of transparent components on layout (#53)

## [0.5.2](https://github.com/ccbrown/iocraft/compare/iocraft-v0.5.1...iocraft-v0.5.2) - 2024-12-25

### Added

- add try_ methods to State, document/reduce panics (#49)

### Fixed

- improve component recycling algorithm (#51)

### Other

- add notes to State::try_ methods

## [0.5.1](https://github.com/ccbrown/iocraft/compare/iocraft-v0.5.0...iocraft-v0.5.1) - 2024-12-20

### Added

- add write function to State (#45)

### Fixed

- rename extend function to avoid std conflicts (#46)

### Other

- rust 1.83 clippy fixes (#47)
- use core instead of std where possible

## [0.5.0](https://github.com/ccbrown/iocraft/compare/iocraft-v0.4.1...iocraft-v0.5.0) - 2024-12-10

### Added

- make async functions send+sync (#38)

## [0.4.1](https://github.com/ccbrown/iocraft/compare/iocraft-v0.4.0...iocraft-v0.4.1) - 2024-12-05

### Added

- enable "std" feature for taffy ([#35](https://github.com/ccbrown/iocraft/pull/35))

## [0.4.0](https://github.com/ccbrown/iocraft/compare/iocraft-v0.3.2...iocraft-v0.4.0) - 2024-11-01

### Other

- fix minor typo

## [0.3.2](https://github.com/ccbrown/iocraft/compare/iocraft-v0.3.1...iocraft-v0.3.2) - 2024-10-04

### Added

- add button component

## [0.3.1](https://github.com/ccbrown/iocraft/compare/iocraft-v0.3.0...iocraft-v0.3.1) - 2024-09-30

### Added

- improve state api so that deadlocks are harder to create, add docs

## [0.3.0](https://github.com/ccbrown/iocraft/compare/iocraft-v0.2.3...iocraft-v0.3.0) - 2024-09-30

### Added

- convenience methods for creating terminal event types
- fullscreen mouse events, calculator example

### Other

- seal hooks, update docs, rm deprecated fn

## [0.2.3](https://github.com/ccbrown/iocraft/compare/iocraft-v0.2.2...iocraft-v0.2.3) - 2024-09-27

### Added

- add position, inset, and gap style props
- allow margins to be negative

### Other

- add test for negative margin

## [0.2.2](https://github.com/ccbrown/iocraft/compare/iocraft-v0.2.1...iocraft-v0.2.2) - 2024-09-26

### Fixed

- explicitly check for keyboard enhancement support before enabling
- make emoji with vs16 space correctly on more platforms

## [0.2.1](https://github.com/ccbrown/iocraft/compare/iocraft-v0.2.0...iocraft-v0.2.1) - 2024-09-26

### Other

- add windows to ci ([#20](https://github.com/ccbrown/iocraft/pull/20))
- use std::io::IsTerminal
- eliminate use of examples symlinks

## [0.2.0](https://github.com/ccbrown/iocraft/compare/iocraft-v0.1.2...iocraft-v0.2.0) - 2024-09-25

### Added

- add use_async_handler hook
- add mock_terminal_render_loop api

### Other

- add more docs, ratatui shoutout, and non_exhaustive attrs

## [0.1.2](https://github.com/ccbrown/iocraft/compare/iocraft-v0.1.1...iocraft-v0.1.2) - 2024-09-24

### Other

- add a few more tests
- expand documentation, add many more doc examples

## [0.1.1](https://github.com/ccbrown/iocraft/compare/iocraft-v0.1.0...iocraft-v0.1.1) - 2024-09-23

### Other

- doc improvements, add example images
- release ([#10](https://github.com/ccbrown/iocraft/pull/10))

## [0.1.0](https://github.com/ccbrown/iocraft/releases/tag/iocraft-v0.1.0) - 2024-09-23

### Fixed

- fix crate dependencies for examples
- fix doc include path resolution

### Other

- explicitly specify iocraft-macros version
- release ([#9](https://github.com/ccbrown/iocraft/pull/9))
- add package descriptions, repositories, and readmes
- key prop, docs, and tests
- documentation pass
- minor simplification
- props docs
- add docs
- add more tests
- improve test coverage
- add fullscreen example
- use_context
- refactor hook logic out of macro
- use_state
- redo hooks mechanism
- use_async refactor, spawn method
- minor refactor
- refactor terminal a bit for testability
- unicode fixes
- add form example
- rename render -> draw
- add a few more tests ([#8](https://github.com/ccbrown/iocraft/pull/8))
- add lots o tests ([#7](https://github.com/ccbrown/iocraft/pull/7))
- add ci ([#1](https://github.com/ccbrown/iocraft/pull/1))
- text underline
- text alignment
- text wrapping
- rm mouse events, avoid problematic cursor saving/restoring
- add mouse events
- typo fix
- handle emoji/different unicode character widths correctly
- rename UseFuture -> UseAsync
- tweaks to input handling
- complete first pass at docs for all public types
- do a pass at about half the docs
- clean up public api
- add license, fix up exports
- more powerful context, mutable props/context
- simplify
- simplify
- input handling and example
- eliminate render loop flickering
- system context
- small refactors, add progress bar example
- refactor stdio hooks
- polish
- cleanup
- non-static content provider props (but not value yet)
- non-static props!
- rm one more send
- less send
- simplify
- way less cloning
- context
- make handles clone
- use_stdout, use_stderr
- simplify
- tests, fix edge cases
- add tests
- convenience/Display functions, add tests
- pretty table
- text weight
- canvas rendering
- finish table example
- iterate on style support, start table example
- rename project

## [0.1.0](https://github.com/ccbrown/iocraft/releases/tag/iocraft-v0.1.0) - 2024-09-23

### Fixed

- fix crate dependencies for examples
- fix doc include path resolution

### Other

- add package descriptions, repositories, and readmes
- key prop, docs, and tests
- documentation pass
- minor simplification
- props docs
- add docs
- add more tests
- improve test coverage
- add fullscreen example
- use_context
- refactor hook logic out of macro
- use_state
- redo hooks mechanism
- use_async refactor, spawn method
- minor refactor
- refactor terminal a bit for testability
- unicode fixes
- add form example
- rename render -> draw
- add a few more tests ([#8](https://github.com/ccbrown/iocraft/pull/8))
- add lots o tests ([#7](https://github.com/ccbrown/iocraft/pull/7))
- add ci ([#1](https://github.com/ccbrown/iocraft/pull/1))
- text underline
- text alignment
- text wrapping
- rm mouse events, avoid problematic cursor saving/restoring
- add mouse events
- typo fix
- handle emoji/different unicode character widths correctly
- rename UseFuture -> UseAsync
- tweaks to input handling
- complete first pass at docs for all public types
- do a pass at about half the docs
- clean up public api
- add license, fix up exports
- more powerful context, mutable props/context
- simplify
- simplify
- input handling and example
- eliminate render loop flickering
- system context
- small refactors, add progress bar example
- refactor stdio hooks
- polish
- cleanup
- non-static content provider props (but not value yet)
- non-static props!
- rm one more send
- less send
- simplify
- way less cloning
- context
- make handles clone
- use_stdout, use_stderr
- simplify
- tests, fix edge cases
- add tests
- convenience/Display functions, add tests
- pretty table
- text weight
- canvas rendering
- finish table example
- iterate on style support, start table example
- rename project
