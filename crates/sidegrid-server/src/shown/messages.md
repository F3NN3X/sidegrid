# What Sidegrid and Rust Panel say to each other

Two pipes on one PC, each made by the program it belongs to: `\\.\pipe\Sidegrid.Shown.<session>` and `\\.\pipe\RustPanel.Shown.<session>`.
Whoever wants something opens the other one's. `messages.jsonl` has an example of each message, and both repositories test against the same
copy of it.

## Rules

- A message is one line of JSON that ends with `\n`, at most 16 KiB with it. Fields that aren't known are left alone.
- Only the user's own programs get at a pipe, nobody over the network, and there is one end of it that is never closed. The rule of each is
  `D:P(A;;GA;;;SY)(A;;GRGW;;;<user>)S:(ML;;NWNR;;;ME)`. Without `NR` a program of low integrity could open it to read, and keep it busy. Before anything is
  read or said, each side looks which program is at the other end, and ends it without a word when it isn't the right one.
- The times count from the answer they follow, whatever is asked meanwhile.
- The client says `hello` first, then the server does. With another `protocol` nothing more is said.
- Then the client asks, one thing at a time, and each has one answer. `no` says why not: `busy` (ask again soon), `not-there`,
  `not-closed`, `changed`, `unknown` (a later version asks that), `failed`, which is also what any other word means.
- A line that is too long, late or not understood ends the connection. Whoever has nothing more to ask closes it: one is served at a time.
- A key is in one answer only: Sidegrid's to `let-go`. It is in no list, log or error, on either side.
- A change of what a message means needs another `protocol`. A new message or field doesn't.

## Rust Panel asks Sidegrid

| Ask | Answer |
| --- | --- |
| `shown` | The displays that have a window on a monitor now. |
| `whose` | Who is to show this display: `window` (Sidegrid), `page` (whoever has its key) or `nobody` (there is no such display). `busy` while one is taken over. |
| `which` | For each of at most 64 hashes of keys (`sha256:` and the hex of it) the display that has it, or null. |
| `let-go` | The window on this monitor is closed. With the port and the key that the display has once it is `taken`: the page is `http://localhost:<port>/#<key>`. Until then the key is good for nothing. Takes up to 10 s. |
| `taken` | The display is a page from here on, and the key counts. Within 10 s of `let-go`, on the same connection. |
| `back` | The panel didn't come after all and is closed: the display is a window on its monitor again. Within 60 s of `taken`, on the same connection. `changed` when it is no longer the one that was taken. |
| `take` | Sidegrid takes this display over from this panel, as when it is asked to in its own studio: it asks for `let-go` over the other pipe. Answered once its window is there. Takes up to 45 s. |

Rust Panel keeps the key before it says `taken`, and opens its panel after the answer. When the connection ends anywhere after `let-go`, it opens
nothing before it has asked `whose`: with `page` the key it kept counts, with `window` Sidegrid's window is back by itself.

## Sidegrid asks Rust Panel

| Ask | Answer |
| --- | --- |
| `shown` | The panels that are on and show a display of Sidegrid's: those that are open, and those that would open without the user doing anything. `fills`: it covers the whole monitor, and is no window that can be moved. |
| `let-go` | This panel is closed, with any other of the same display, and none of them opens until the connection ends. Within 10 s. |
| `taken` | The display is Sidegrid's from here on, so the panel stays off, also after a new start. Comes within 40 s of `let-go`. |

When the connection ends after `let-go` without `taken`, Rust Panel asks `whose`, again as long as it is `busy` or nobody answers: with `page` it
shows its panel again, with the address it had, and with `window` it stays off.

It asks `whose` also before it opens a panel of a display of Sidegrid's at its own start, or when the user turns one on: the user can have put
the display back in a window while Rust Panel was away. It opens nothing until it hears `page`. On `busy`, or when nobody answers, it asks again,
however long that takes: no answer is never a yes. With `window` the panel is off. With `nobody` there is no window that it could be over, so it
may open.

Sidegrid puts such a display back in a window by itself only when Rust Panel has no pipe, or says in `shown` that no panel has it. When there is a
pipe and nobody answers, it does nothing.
