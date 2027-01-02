<p align="center"><img src="clawd.svg" width="140" alt="Clawd"></p>

<p align="center"><a href="#clawd">Türkçe</a> · <a href="#clawd-english">English</a></p>

# Clawd

Claude Code'un terminaldeki yengeci, masaüstünde yaşayan bir maskot olarak. Ekranın altında
gezer, klavyeyle kontrol edilir, tıklayınca Claude Code ya da Antigravity ile sohbet açar. Birden fazla ekran varsa
aralarında yürür.

Rust ve GTK4 ile yazıldı. Kişisel bir projedir, Anthropic'in ya da Google'ın resmî bir ürünü değildir.

## Nerede çalışır?

Belirleyici olan dağıtım değil, **masaüstü ortamıdır**. Wayland ve
[layer-shell](https://wayland.app/protocols/wlr-layer-shell-unstable-v1) desteği gerekir.

| Masaüstü | Durum |
|---|---|
| niri | Çalışır, denendi (tek ekranla) |
| KDE Plasma (Wayland) | Çalışır, KWin üzerinde iki ekranla denendi |
| Hyprland, Sway, COSMIC | Çalışması beklenir, denenmedi |
| GNOME | **Çalışmaz**, layer-shell desteği yok |
| X11 oturumları (XFCE, Cinnamon, i3 vb.) | **Çalışmaz** |

Desteklenmeyen bir masaüstünde açılırsa bunu söyleyip kapanır.

## Gereksinimler

- GTK 4.14 veya üstü ve gtk4-layer-shell
- Rust 1.92 veya üstü (dağıtımınki eskiyse [rustup](https://rustup.rs) ile)
- Sohbet için kurulu ve oturum açılmış [Claude Code](https://code.claude.com) (`claude`) veya
  Antigravity CLI (`agy`). Yoksa yengeç yine gezer, yalnızca sohbet çalışmaz.

| Dağıtım | Paketler |
|---|---|
| Arch, CachyOS | `sudo pacman -S --needed base-devel gtk4 gtk4-layer-shell rust` |
| Fedora | `sudo dnf install gcc gtk4-devel gtk4-layer-shell-devel` |
| Debian 13+, Ubuntu 25.04+ | `sudo apt install build-essential libgtk-4-dev libgtk4-layer-shell-dev` |

Yalnızca Arch tabanlı bir sistemde (CachyOS) derlenip denendi. Ubuntu 24.04'ün depolarında
gtk4-layer-shell yoktur, orada kaynaktan derlemek gerekir.

## Kurulum

    ./install.sh

Betik programı derler, `~/.local/bin/clawd` olarak kurar ve uygulama menüsüne ekler. Kodu
değiştirdikten sonra da aynı komutla yeniden kurulur; açık olan Clawd'ı kapatıp açmak gerekir.

Kaldırmak için:

    clawd quit
    rm -rf ~/.config/clawd ~/.local/share/clawd ~/.local/bin/clawd \
       ~/.local/share/applications/dev.clawd.Clawd.desktop \
       ~/.local/share/icons/hicolor/scalable/apps/clawd.svg

## Ayarlar

Dosya `~/.config/clawd/config.toml`. İlk açılışta açıklamalarıyla oluşur; sağ tık menüsündeki
**Ayarlar** onu açar. Kaydedilince hemen uygulanır. Hata varsa Clawd hangi satırda olduğunu söyler
ve eski ayarlarla devam eder.

| Ayar | Varsayılan | Anlamı |
|---|---|---|
| `language` | `"auto"` | `"auto"`, `"tr"` veya `"en"` |
| `look.color` | `"#d77757"` | yengecin ve balonun rengi |
| `look.eye_color` | `"#171210"` | göz rengi |
| `look.size` | `5` | boy, 2-20 |
| `behavior.wander` | `true` | kendi kendine gezsin mi |
| `behavior.walk_speed` | `70` | yürüme hızı, 20-400 |
| `behavior.sleep_after` | `3` | kaç dakika sonra uykusu gelsin, 0 ise hiç |
| `behavior.move_pointer` | `true` | sohbet açılınca fare "Sor" düğmesine gelsin mi |
| `behavior.start_screen` | `""` | açılacağı ekran, ör. `"eDP-1"` |
| `ai.backend` | `"claude"` | yanıtlayan araç: `"claude"` (Claude Code) veya `"antigravity"` (`agy`) |
| `ai.model` | `""` | yanıtlayan model, ör. `"claude sonnet 5.6"`, `"gemini neon"`; boşsa aracın varsayılanı |
| `ai.directory` | `"~"` | yapay zekânın çalışacağı klasör |
| `ai.access` | `"read"` | `"read"` yalnızca okur, `"edit"` dosya yazar, komut çalıştırır, uygulama açar |
| `ai.effort` | `""` | düşünme düzeyi: `low`, `medium`, `high`, `xhigh`, `max` (Antigravity'de `max` yok) |
| `ai.shell` | `""` | komutların çalışacağı kabuk, ör. `"fish"`; boşsa aracın varsayılanı |
| `ai.history` | `true` | sohbetler terminaldeki geçmişte kalsın mı; `false` ise sohbet bitince silinir |
| `ai.command` | `""` | aracın yolu, boşsa kendiliğinden bulunur |
| `ai.instructions` | `""` | eklenecek talimat |

`look.color`, `[look]` başlığı altındaki `color` demektir. Dosyanın sonunda, yorum satırları içinde
bütün ayarların doldurulmuş bir örneği vardır.

## Kullanım

| Ne | Nasıl |
|---|---|
| Sohbet | yengece tıkla ya da `clawd chat` |
| Klavye kontrolü | çift tıkla ya da `clawd control` |
| Taşı, fırlat | sürükleyip bırak |
| Menü | sağ tık |
| Numara yaptır | tıkla, menüden **Numara yap** ya da `clawd trick [AD]` |
| Uyut, kapat | `clawd sleep`, `clawd quit` |

Sohbet açılınca fare "Sor" düğmesinin üstüne gelir: yaz ve tıkla ya da `Enter`'a bas. Bunun için
masaüstünün sanal fare desteği (wlr-virtual-pointer) gerekir; KDE'de yoktur, orada fare yerinde kalır.

### Sohbette klavye

| Tuş | Ne yapar |
|---|---|
| `Enter` | sorar |
| `Shift+Enter` | alt satıra geçer; uzun yazı kendiliğinden geçer |
| `↑` `↓` | önceki soruları kutuya getirir; Clawd kapanınca unutulur. Çok satırlı yazıda önce satırlar arasında gezer |
| `PageUp` `PageDown` | konuşmayı kaydırır |
| `Ctrl+V`, `Ctrl+Shift+V` | yapıştırır |
| `Ctrl+C` | seçili yazıyı kopyalar; seçim yoksa son yanıtın tamamını |
| `Esc` | sohbeti kapatır |

### Klavye kontrolü

| Tuş | Ne yapar |
|---|---|
| `←` `→` veya `A` `D` | yürü |
| `Shift` | koş |
| `Space`, `↑` veya `W` | zıpla |
| `↓` veya `S` | çömel |
| `E` | el salla |
| `T` | numara yap |
| `Enter` | sohbeti aç |
| `Esc` | kontrolden çık |

Bu mod açıkken klavye yengeçtedir, başka pencereye yazılamaz.

### Animasyonlar

Açılınca ekranın ortasında kum kabarır, yengecin gözleri çıkıp etrafa bakar; sonra kum saçarak fırlar,
bir takla atıp yere iner ve el sallar. Beklemek istemezsen gözleri çıkınca tıkla. `clawd chat` gibi bir
komutla açtıysan komut, yere inince çalışır.

Gövdesi esner: zıplamadan önce çömelir, inince ve duvara çarpınca ezilip açılır. Fırlatınca yuvarlanır,
seker, kayarak durur. Sürüklerken elden sarkıp sallanır. Koşarken duvara toslarsa geri teper. Zıplama
tuşuna kısa basarsan alçak zıplar.

Claude Code'da terminaldeki maskota tıklayınca oynayan 11 numarayı yapar: `wink`, `look`, `jump`,
`cheer`, `waddle`, `boop`, `sneeze`, `spin`, `coin-hop`, `peekaboo`, `poof`. Her tıklamada ve boş
kaldığında arada bir rastgele birini seçer.

Yanıt hazırlanırken ne yapıldığını gösterir: düşünürken noktalar, dosya okuyup yazarken elinde
kâğıt, komut ya da başka bir araç çalışırken önünde laptop.

Kapatınca el sallar, döne döne sıçrayıp ekranın altına düşer, son bir kez göz kırpıp gider. Beklemek
istemezsen ikinci `clawd quit` hemen kapatır; giderken `clawd` yazarsan geri döner.

### Uyku

Üç dakika ilgilenilmezse uykusu gelir, bulunduğu ekranın sağ alt köşesine yürür ve orada uyur.
Tıklayınca uyanır. Sağ tık menüsünde:

- **Uyu:** uyku yerine gider ve uyur.
- **Burada uyu:** durduğu yeri uyku yeri yapar. Yer hatırlanır (`~/.local/share/clawd/bed`).
- **Sağ alt köşede uyu:** seçilen yeri unutur, köşeye döner.

Seçilen yerin ekranı takılı değilse köşede uyur.

### Birden fazla ekran

Ekranlar yan yana tek bir zemin gibi çalışır. Yengeç kenardan yürüyüp öbür ekrana geçer; kendi
başına, klavyeyle ya da sürüklenerek. Menüdeki "Diğer ekrana yürü" onu yollar. Tam ekran bir
pencerenin arkasında kalır.

### Komut satırı

`--dir KLASÖR`, `--output EKRAN` ve `--size N` ayar dosyasının önüne geçer. Yalnızca Clawd ilk
açılırken geçerlidir. Tam liste: `clawd --help`.

## Kısayol ve otomatik başlatma

**niri**

    Mod+K { spawn "clawd" "control"; }
    Mod+Shift+K { spawn "clawd" "chat"; }

    spawn-at-startup "clawd"

İlk ikisi `binds` bloğunun içine, sonuncusu dışına yazılır.

**Sway**

    bindsym $mod+k exec clawd control
    bindsym $mod+Shift+k exec clawd chat
    exec clawd

Sway'in varsayılan ayarında bu tuşlar odak ve taşıma için kullanılır, gerekirse başka tuş seç.

**Diğerleri:** masaüstünün kısayol ayarında `clawd control` ve `clawd chat` komutlarını bir
tuşa bağlamak yeterlidir.

## Yapay zekâ

Sorular `claude -p` ya da `agy --print` ile yanıtlanır ve o hesabın kullanım kotasından düşer.
Aracı `ai.backend`, modeli `ai.model` seçer:

| `backend` | `model` |
|---|---|
| `"claude"` | `"claude sonnet 5.6"`, `"Claude Opus"` (sürümsüz: en yenisi) |
| `"antigravity"` | `"gemini neon"`, `"gemini 4 neon high"`, `"claude sonnet 5.5"`, `"claude opus 5.5"` |

Antigravity'deki Claude modelleri Claude Code'dakilerle aynı değildir ve sürümü yazmak gerekir; tam
liste için `agy models`. `model` boşsa aracın kendi varsayılan modeli yanıtlar.

Sohbet, "Yeni sohbet" denene, araç ya da klasör değişene veya Clawd kapatılana kadar aynı
oturumda sürer.

Varsayılan `access = "read"` ile dosya değiştirmek ve komut çalıştırmak engellenir. `agy` bu
kipte normalde sormadan ikisini de yapar; Clawd onu yalnızca kendi başlattığı oturum için geçerli
`deny` kurallarıyla çalıştırır, `agy` ayarlarına dokunmaz.

`access = "edit"` bilgisayara tam erişim verir: her klasöre yazar, komut çalıştırır, uygulama açar ve
**sana sormaz**. Claude `auto` kipinde çalışır; komutları bir denetleyici inceler ve tehlikeli
bulduklarını reddeder. `agy` için böyle bir denetim eklenmez.

Claude Code kendi başına yalnızca bash ve zsh, `agy` ise yalnızca bash kullanabilir. `ai.shell` başka
bir kabuksa Clawd modele komutları `fish -c '…'` biçiminde yazmasını söyler.

Sohbet sürerken `access`, `shell` ya da `instructions` değişirse yenisi sonraki soruda geçerli olur.

### İnternet kesilirse

Clawd bağlantının koptuğunu yaklaşık 10 saniyede fark eder, balonda "İnternet yok" yazar ve bekler.
İnternet gelince kendiliğinden sürer: henüz bir iş yapılmadıysa soruyu yeniden sorar, yapıldıysa
modelden kaldığı yerden devam etmesini ister. Beklerken **Durdur** vazgeçer. Bilgisayarda süren bir
komut internet kesildi diye yarıda bırakılmaz.

### Geçmiş

Sohbetler terminaldeki geçmişte de görünür ve oradan sürdürülebilir:

- **Claude:** `ai.directory` klasöründe `claude --resume` ya da `/resume`. Başka klasördeysen
  `Ctrl+A` bütün projeleri gösterir.
- **Antigravity:** `agy` içinde `/resume`.

Claude Code, `claude -p` ile açılan sohbetleri kaydeder ama listelemez. Clawd bu yüzden yanıt bitince
kayıttaki ilk mesajın `entrypoint` alanını `sdk-cli` yerine `cli` yapar. Bu belgelenmiş bir özellik
değildir, Claude Code'un ileriki bir sürümünde çalışmayabilir. O zaman da `claude --resume KİMLİK`
çalışır.

`history = false` iken sohbet, sürebilmesi için bitene kadar diskte durur. "Yeni sohbet" deyince, araç,
klasör ya da bu ayar değişip yeni soru sorulunca veya Clawd kapanınca silinir. Clawd düzgün kapanmazsa
kalanlar bir sonraki açılışta silinir. Yalnızca bu bilgisayardaki kayıt silinir; ayar kapatılmadan
önceki sohbetlere dokunulmaz.

## Geliştirme

    cargo test
    cargo clippy --all-targets

- `src/crab.rs`: davranış ve fizik (GTK'sız, testli)
- `src/anim.rs`: numaraların kareleri ve süreleri (GTK'sız, testli)
- `src/stage.rs`: çizim
- `src/screen.rs`: her ekrandaki şeffaf katman
- `src/chat.rs`: konuşma balonu
- `src/net.rs`: internet var mı
- `src/recall.rs`: önceki sorular
- `src/desktop.rs`: etkin ekranı değiştirme, fareyi taşıma
- `src/ai.rs`: `claude` ve `agy` süreçleri, akış çözümü
- `src/history.rs`: terminaldeki geçmişe ekleme ve silme
- `src/config.rs`: ayar dosyası
- `src/i18n.rs`, `src/text/`: arayüz metinleri (yeni dil buraya eklenir)
- `src/main.rs`: ekranlar, girdi, komutlar

---

# Clawd (English)

The crab from Claude Code's terminal, living on your desktop as a mascot. It walks along the bottom of
the screen, can be controlled with the keyboard, and opens a chat with Claude Code or Antigravity when
you click it. If you have more than one screen, it walks between them.

Written in Rust and GTK4. This is a personal project, not an official product of Anthropic or Google.

## Where does it run?

What matters is the **desktop environment**, not the distribution. It needs Wayland and
[layer-shell](https://wayland.app/protocols/wlr-layer-shell-unstable-v1) support.

| Desktop | Status |
|---|---|
| niri | Works, tested (with one screen) |
| KDE Plasma (Wayland) | Works, tested on KWin with two screens |
| Hyprland, Sway, COSMIC | Expected to work, not tested |
| GNOME | **Does not work**, no layer-shell support |
| X11 sessions (XFCE, Cinnamon, i3 etc.) | **Does not work** |

If started on an unsupported desktop, it says so and exits.

## Requirements

- GTK 4.14 or newer and gtk4-layer-shell
- Rust 1.92 or newer (use [rustup](https://rustup.rs) if your distribution's is older)
- For the chat, [Claude Code](https://code.claude.com) (`claude`) or the Antigravity CLI (`agy`),
  installed and signed in. Without them the crab still walks around, only the chat does not work.

| Distribution | Packages |
|---|---|
| Arch, CachyOS | `sudo pacman -S --needed base-devel gtk4 gtk4-layer-shell rust` |
| Fedora | `sudo dnf install gcc gtk4-devel gtk4-layer-shell-devel` |
| Debian 13+, Ubuntu 25.04+ | `sudo apt install build-essential libgtk-4-dev libgtk4-layer-shell-dev` |

It has only been built and tested on an Arch-based system (CachyOS). Ubuntu 24.04 does not have
gtk4-layer-shell in its repositories; there you need to build it from source.

## Installation

    ./install.sh

The script builds the program, installs it as `~/.local/bin/clawd` and adds it to the application menu.
After changing the code, reinstall with the same command; a running Clawd has to be closed and reopened.

To uninstall:

    clawd quit
    rm -rf ~/.config/clawd ~/.local/share/clawd ~/.local/bin/clawd \
       ~/.local/share/applications/dev.clawd.Clawd.desktop \
       ~/.local/share/icons/hicolor/scalable/apps/clawd.svg

## Settings

The file is `~/.config/clawd/config.toml`. It is created with explanations on first start; **Settings** in
the right-click menu opens it. Changes apply as soon as you save. If there is a mistake, Clawd tells you
which line it is on and carries on with the old settings.

| Setting | Default | Meaning |
|---|---|---|
| `language` | `"auto"` | `"auto"`, `"tr"` or `"en"` |
| `look.color` | `"#d77757"` | color of the crab and its bubble |
| `look.eye_color` | `"#171210"` | eye color |
| `look.size` | `5` | size, 2-20 |
| `behavior.wander` | `true` | whether it wanders around on its own |
| `behavior.walk_speed` | `70` | walking speed, 20-400 |
| `behavior.sleep_after` | `3` | minutes before it gets sleepy, 0 for never |
| `behavior.move_pointer` | `true` | whether the mouse moves onto the "Ask" button when the chat opens |
| `behavior.start_screen` | `""` | screen to start on, e.g. `"eDP-1"` |
| `ai.backend` | `"claude"` | the tool that answers: `"claude"` (Claude Code) or `"antigravity"` (`agy`) |
| `ai.model` | `""` | the model that answers, e.g. `"claude sonnet 5.6"`, `"gemini neon"`; empty for the tool's default |
| `ai.directory` | `"~"` | folder the AI works in |
| `ai.access` | `"read"` | `"read"` only reads; `"edit"` writes files, runs commands and opens apps |
| `ai.effort` | `""` | thinking level: `low`, `medium`, `high`, `xhigh`, `max` (Antigravity has no `max`) |
| `ai.shell` | `""` | shell that commands run in, e.g. `"fish"`; empty for the tool's default |
| `ai.history` | `true` | whether chats stay in the terminal history; if `false`, they are deleted when the chat ends |
| `ai.command` | `""` | path of the tool, found automatically if empty |
| `ai.instructions` | `""` | extra instructions |

`look.color` means `color` under the `[look]` heading. At the end of the file there is a filled-in example
of every setting, inside comments.

## Usage

| What | How |
|---|---|
| Chat | click the crab, or `clawd chat` |
| Keyboard control | double-click, or `clawd control` |
| Move it, throw it | drag and drop |
| Menu | right-click |
| Make it do a trick | click it, **Do a trick** in the menu, or `clawd trick [NAME]` |
| Put it to sleep, quit | `clawd sleep`, `clawd quit` |

When the chat opens, the mouse moves onto the "Ask" button: type, then click or press `Enter`. This needs
virtual pointer support (wlr-virtual-pointer) from the desktop; KDE does not have it, so there the mouse
stays where it is.

### Keyboard in the chat

| Key | What it does |
|---|---|
| `Enter` | asks |
| `Shift+Enter` | starts a new line; long text wraps on its own |
| `↑` `↓` | brings earlier questions into the box; they are forgotten when Clawd quits. In multi-line text it moves between lines first |
| `PageUp` `PageDown` | scrolls the conversation |
| `Ctrl+V`, `Ctrl+Shift+V` | pastes |
| `Ctrl+C` | copies the selected text, or the whole last answer if nothing is selected |
| `Esc` | closes the chat |

### Keyboard control

| Key | What it does |
|---|---|
| `←` `→` or `A` `D` | walk |
| `Shift` | run |
| `Space`, `↑` or `W` | jump |
| `↓` or `S` | crouch |
| `E` | wave |
| `T` | do a trick |
| `Enter` | open the chat |
| `Esc` | leave keyboard control |

While this mode is on, the crab has the keyboard and you cannot type into other windows.

### Animations

When it starts, sand swells up in the middle of the screen and the crab's eyes pop out and look around;
then it bursts out scattering sand, does a somersault, lands and waves. If you don't want to wait, click
once the eyes are out. If you started it with a command such as `clawd chat`, the command runs when it
lands.

Its body is stretchy: it crouches before a jump, and squashes and springs back when it lands or hits a
wall. When thrown it rolls, bounces and slides to a stop. When dragged it dangles and swings from your
hand. If it runs into a wall it is knocked back. A short press of the jump key gives a low jump.

It does the 11 tricks that play when you click the mascot in Claude Code's terminal: `wink`, `look`,
`jump`, `cheer`, `waddle`, `boop`, `sneeze`, `spin`, `coin-hop`, `peekaboo`, `poof`. It picks a random one
on every click, and now and then when it is idle.

While an answer is being prepared it shows what is going on: dots while thinking, a sheet of paper in its
hand while reading and writing files, a laptop in front of it while a command or another tool is running.

When you quit, it waves, leaps up spinning, drops to the bottom of the screen, winks one last time and
leaves. If you don't want to wait, a second `clawd quit` closes it immediately; if you type `clawd` while it
is leaving, it comes back.

### Sleep

After three minutes without attention it gets sleepy, walks to the bottom right corner of the screen it is
on and sleeps there. Clicking wakes it up. In the right-click menu:

- **Sleep:** goes to its sleeping spot and sleeps.
- **Sleep here:** makes the place where it stands its sleeping spot. The spot is remembered
  (`~/.local/share/clawd/bed`).
- **Sleep in the right corner:** forgets the chosen spot and goes back to the corner.

If the screen with the chosen spot is not connected, it sleeps in the corner.

### More than one screen

The screens act as one continuous floor, side by side. The crab walks off the edge onto the next screen,
whether on its own, under keyboard control or by being dragged. "Walk to the next screen" in the menu sends
it there. It stays behind fullscreen windows.

### Command line

`--dir FOLDER`, `--output SCREEN` and `--size N` override the config file. They only apply when Clawd is
first started. Full list: `clawd --help`.

## Shortcuts and autostart

**niri**

    Mod+K { spawn "clawd" "control"; }
    Mod+Shift+K { spawn "clawd" "chat"; }

    spawn-at-startup "clawd"

The first two go inside the `binds` block, the last one outside it.

**Sway**

    bindsym $mod+k exec clawd control
    bindsym $mod+Shift+k exec clawd chat
    exec clawd

Sway's default config uses these keys for focusing and moving windows; pick other keys if needed.

**Others:** binding the commands `clawd control` and `clawd chat` to keys in your desktop's shortcut
settings is enough.

## AI

Questions are answered with `claude -p` or `agy --print` and count against that account's usage quota.
`ai.backend` selects the tool and `ai.model` the model:

| `backend` | `model` |
|---|---|
| `"claude"` | `"claude sonnet 5.6"`, `"Claude Opus"` (no version: the latest) |
| `"antigravity"` | `"gemini neon"`, `"gemini 4 neon high"`, `"claude sonnet 5.5"`, `"claude opus 5.5"` |

The Claude models in Antigravity are not the same as those in Claude Code, and you have to give the
version; for the full list run `agy models`. If `model` is empty, the tool's own default model answers.

A chat continues in the same session until you choose "New chat", the tool or folder changes, or Clawd is
closed.

With the default `access = "read"`, changing files and running commands are blocked. In this mode `agy`
would normally do both without asking; Clawd runs it with `deny` rules that apply only to the session it
starts itself, and does not touch your `agy` settings.

`access = "edit"` gives full access to the computer: it writes to any folder, runs commands, opens apps and
**does not ask you**. Claude runs in `auto` mode, where a checker reviews the commands and rejects those it
finds dangerous. No such check is added for `agy`.

On their own, Claude Code can only use bash and zsh, and `agy` only bash. If `ai.shell` is another shell,
Clawd tells the model to write commands in the form `fish -c '…'`.

If `access`, `shell` or `instructions` changes during a chat, the new value applies from the next question.

### If the internet goes down

Clawd notices that the connection is gone in about 10 seconds, writes "No internet" in the bubble and waits.
When the internet is back it carries on by itself: if nothing had been done yet it asks the question again,
otherwise it asks the model to continue where it left off. **Stop** gives up while it is waiting. A command
running on the computer is not cut short because the internet went down.

### History

Chats also show up in the terminal history and can be continued from there:

- **Claude:** `claude --resume` or `/resume` in the `ai.directory` folder. If you are in another folder,
  `Ctrl+A` shows all projects.
- **Antigravity:** `/resume` inside `agy`.

Claude Code saves chats opened with `claude -p` but does not list them. So when an answer is finished, Clawd
changes the `entrypoint` field of the first message in the record from `sdk-cli` to `cli`. This is not a
documented feature and may stop working in a future version of Claude Code. Even then,
`claude --resume ID` works.

With `history = false`, a chat stays on disk until it ends, so that it can continue. It is deleted when you
choose "New chat", when you ask a new question after the tool, folder or this setting has changed, or when
Clawd closes. If Clawd does not shut down cleanly, the leftovers are deleted the next time it starts. Only
the record on this computer is deleted; chats from before the setting was turned off are left alone.

## Development

    cargo test
    cargo clippy --all-targets

- `src/crab.rs`: behavior and physics (no GTK, tested)
- `src/anim.rs`: frames and timings of the tricks (no GTK, tested)
- `src/stage.rs`: drawing
- `src/screen.rs`: the transparent layer on each screen
- `src/chat.rs`: speech bubble
- `src/net.rs`: whether there is internet
- `src/recall.rs`: earlier questions
- `src/desktop.rs`: switching the active screen, moving the mouse
- `src/ai.rs`: `claude` and `agy` processes, stream parsing
- `src/history.rs`: adding to and deleting from the terminal history
- `src/config.rs`: config file
- `src/i18n.rs`, `src/text/`: interface texts (new languages are added here)
- `src/main.rs`: screens, input, commands
