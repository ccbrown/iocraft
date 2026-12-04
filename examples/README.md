# Examples

In this directory, you'll find many examples for various concepts and features of [iocraft](https://github.com/ccbrown/iocraft/).

To run any of the examples, use `cargo run --example NAME`. For example, to run the table example: `cargo run --example table`

## Table of Contents

|Example|Preview|
|---|:---:|
|[borders.rs](./borders.rs)<br />Showcases various border styles.|![preview](./images/borders.png)|
|[calculator.rs](./calculator.rs)<br />Uses clickable buttons to provide a calculator app with light/dark mode themes.|![preview](./images/calculator.png)|
|[context.rs](./context.rs)<br />Demonstrates using a custom context via `ContextProvider` and `use_context`.|![preview](./images/context.png)|
|[counter.rs](./counter.rs)<br />Renders a dynamic component which spawns a future to increment a counter every 100ms.|![preview](./images/counter.png)|
|[external_editor.rs](./external_editor.rs)<br />Temporarily hands the terminal to the editor configured in `$EDITOR`. Run with `cargo run --example external_editor -- FILE`.|![External editor example running in a terminal](./images/external_editor.png)|
|[form.rs](./form.rs)<br />Displays a form prompting the user for input into multiple text fields. Uses mutable reference props to surface the user's input to the caller once the form is submitted.|![preview](./images/form.png)|
|[fullscreen.rs](./fullscreen.rs)<br />Takes over the full terminal, rendering to an alternate buffer and preventing the user from scrolling.|![preview](./images/fullscreen.png)|
|[hello_world.rs](./hello_world.rs)<br />Hello, world!|![preview](./images/hello-world.png)|
|[overlap.rs](./overlap.rs)<br />Uses absolute positioning to create overlapping elements.|![preview](./images/overlap.png)|
|[progress_bar.rs](./progress_bar.rs)<br />Renders a dynamic progress bar which fills up and then exits.|![preview](./images/progress_bar.png)|
|[scrolling.rs](./scrolling.rs)<br />Demonstrates using `ScrollView` to implement scrollable text.|![preview](./images/scrolling.png)|
|[seekable_progress.rs](./seekable_progress.rs)<br />Uses `use_component_rect()` and local mouse events to make a progress bar clickable even when it is narrower than the terminal.|![Seekable progress bar at 43%](./images/seekable_progress.png)|
|[table.rs](./table.rs)<br />Displays a list of users provided by reference via properties.|![preview](./images/table.png)|
|[use_input.rs](./use_input.rs)<br />Demonstrates using keyboard input to move a 👾.|![preview](./images/use_input.png)|
|[use_output.rs](./use_output.rs)<br />Continuously logs text output above the rendered component.|![preview](./images/use_output.png)|
|[weather.rs](./weather.rs)<br />Demonstrates asynchronous loading of data from remote APIs in response to user input.|![preview](./images/weather.png)|

## Grid layouts

[`grid.rs`](./grid.rs) uses `Display::Grid` to arrange a header, sidebar, and two
content panels. It combines fractional column widths with row and column spans.
Taffy's sizing and placement helpers are available through `iocraft::taffy`;
absolute track lengths are measured in terminal cells.

Run it with `cargo run --example grid`.
