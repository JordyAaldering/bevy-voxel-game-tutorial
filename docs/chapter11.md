# Performance debugging

At this point, I would like to see some performance statistics.
What is my frame rate?
How many entities are there?
How many chunks are loaded?
However, I don't want to put all of this in the game view.

Minecraft has its famous [debug screen](https://minecraft.wiki/w/Debug_screen), a wall of text on top of the game.
I find it very hard to read.
Some plots and interactivity would be much nicer, and that's hard to do well in the game itself.

So instead, let's make a browser-based debug dashboard:

- The game runs a small web server, which serves a web page and streams selected metrics over a [WebSocket](https://developer.mozilla.org/en-US/docs/Web/API/WebSockets_API).
- The web page connects to that WebSocket, and shows the values as they come in.

The dashboard can be on a second monitor, it doesn't cost any space in the game, and we get the entire web ecosystem for drawing graphs.
It's also a nice excuse to look at async Rust outside of Bevy.

## Dependencies

We need a few new crates:

```toml
[dependencies]
async-compat = "0.2"
axum = { version = "0.8", features = ["ws"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
tokio = { version = "1", features = ["rt-multi-thread", "macros", "net", "sync", "time"] }
```

- [axum](https://docs.rs/axum) is a web framework, which we use to serve the dashboard and the WebSocket.
- [tokio](https://tokio.rs) is the async runtime that axum is built on.
- [async-compat](https://docs.rs/async-compat) lets us run tokio-based futures on Bevy's own task pools, so we don't need to manage a separate thread or runtime ourselves.
- [serde](https://serde.rs) and `serde_json` turn the metrics into JSON, which is easy to read in JavaScript. JSON stays the wire format for this browser-only telemetry boundary; editable game data uses TOML instead.

Axum has a nice [WebSocket example](https://github.com/tokio-rs/axum/blob/main/examples/websockets/src/main.rs), and the documentation of [`axum::extract::ws`](https://docs.rs/axum/latest/axum/extract/ws/) explains the rest.

## The telemetry plugin

We wrap everything in a `TelemetryPlugin`, just like we did for the screenshot and physics plugins.
It has two halves, which run in very different worlds: the server, which is async code that knows nothing about Bevy, and a system that collects the metrics from Bevy.

### Collecting metrics

Bevy already measures a lot for us in its [diagnostics](https://docs.rs/bevy/latest/bevy/diagnostic/index.html).
Add the `FrameTimeDiagnosticsPlugin` and the `EntityCountDiagnosticsPlugin` in the telemetry plugin, and the values show up in the `DiagnosticsStore` resource.
`diagnostics.get(&FrameTimeDiagnosticsPlugin::FPS)` gives the frame rate diagnostic, and its `smoothed()` value is an average over the last few frames, which is easier to read than the raw value.

Put the values you want in a `Telemetry` struct that derives `Serialize` and `Clone`.
The frame rate, frame time, and entity count are a good start.
Then add a system that fills a new snapshot.
It doesn't need to run every frame: nobody can read numbers that change sixty times per second.
I run it every 250 milliseconds, with the `on_timer` run condition.

### Sharing the snapshot

How does the snapshot get from the Bevy system to the server?
The server runs on another thread, so we need a channel.
A [`tokio::sync::watch`](https://docs.rs/tokio/latest/tokio/sync/watch/index.html) channel fits perfectly: it holds only the latest value, and receivers can wait until it changes.
We don't care about old snapshots, only the newest one.

Create the channel in the plugin's `build` function.
The sender goes into a `TelemetryPublisher` resource, so the collect system can `send_replace` each new snapshot.
The receiver goes to the server.

### Running the server

The server is an async function that builds an axum `Router` with two routes:

- `/` returns the dashboard page.
  I keep the HTML in a separate file and embed it in the binary with `include_str!`, so the game doesn't need to find the file at runtime.
- `/ws` upgrades the connection to a WebSocket.
  The handler loops: send the current snapshot as JSON, then `await` until the watch channel changes.
  Stop when sending fails, which means the browser has closed the page.

Give the router the receiver with `with_state`, and bind it to `127.0.0.1:3000`.
Binding to `127.0.0.1` rather than `0.0.0.0` means only your own computer can reach the dashboard.
Log the address with `info!`, so you can click it in the terminal.

We spawn the server as a task on Bevy's `IoTaskPool`, so it runs outside the game loop and never blocks it.
Axum expects a tokio runtime, which Bevy's task pools don't provide, so we wrap the future in `Compat::new`.
Then `detach` the task: we never need its result, and the server should run until the game exits.

```rust
impl Plugin for TelemetryPlugin {
    fn build(&self, app: &mut App) {
        let (sender, receiver) = watch::channel(Telemetry::default());

        IoTaskPool::get()
            .spawn(Compat::new(run_server(receiver)))
            .detach();

        app.insert_resource(TelemetryPublisher(sender))
            .add_systems(Update, collect_telemetry
                .run_if(on_timer(Duration::from_millis(250))));
    }
}
```

Adding it to the game is then a single line: `TelemetryPlugin`.

## The dashboard

The web page itself is plain HTML and JavaScript.
It opens a `WebSocket` to `ws://${location.host}/ws`, parses every message with `JSON.parse`, and writes the values into the page.
When the connection closes, for example because you restarted the game, it tries to reconnect after a second.

You can really take this quite far, and implement a full-featured dashboard with multiple pages, graphs, and so on.
I'm no web developer, so I'll keep it simple, but feel free to go wild!
In later chapters, I add a few more numbers: for example how many chunks are in each phase of generation.

You could even go a step further and make the game configurable from the dashboard, for example for toggling gizmos.
However, I prefer to keep the dashboard read-only, and use `bevy-inspector-egui` for settings instead.
Those windows are starting to pile up though; we'll do something about that in the next chapter.

## Feature gate

If you ever share your game, you probably don't want to ship the debug dashboard with it.
We could gate the dashboard and its dependencies behind a [Cargo feature](https://doc.rust-lang.org/cargo/reference/features.html), so it's only compiled when you ask for it.
I don't do that for now, because switching features means recompiling, and I want the dashboard available all the time while developing.
