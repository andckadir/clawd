<p align="center"><img src="clawd.svg" width="140" alt="Clawd"></p>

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

Claude Code'da terminaldeki maskota tıklayınca oynayan 11 numarayı yapar: `wink`, `look`, `jump`,
`cheer`, `waddle`, `boop`, `sneeze`, `spin`, `coin-hop`, `peekaboo`, `poof`. Her tıklamada ve boş
kaldığında arada bir rastgele birini seçer.

Yanıt hazırlanırken ne yapıldığını gösterir: düşünürken noktalar, dosya okuyup yazarken elinde
kâğıt, komut ya da başka bir araç çalışırken tencere.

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
bir kabuksa Clawd modele komutları `fish -c '…'` biçiminde yazmasını söyler. `agy`'de bu talimat yeni
sohbette geçerli olur.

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
- `src/recall.rs`: önceki sorular
- `src/desktop.rs`: etkin ekranı değiştirme, fareyi taşıma
- `src/ai.rs`: `claude` ve `agy` süreçleri, akış çözümü
- `src/history.rs`: terminaldeki geçmişe ekleme ve silme
- `src/config.rs`: ayar dosyası
- `src/i18n.rs`, `src/text/`: arayüz metinleri (yeni dil buraya eklenir)
- `src/main.rs`: ekranlar, girdi, komutlar
