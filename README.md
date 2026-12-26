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
| `ai.backend` | `"claude"` | `"claude"` veya `"antigravity"` |
| `ai.directory` | `"~"` | yapay zekânın çalışacağı klasör |
| `ai.access` | `"read"` | `"read"` yalnızca okur, `"edit"` dosya da değiştirir |
| `ai.model` | `""` | model adı, boşsa aracın varsayılanı |
| `ai.command` | `""` | aracın yolu, boşsa kendiliğinden bulunur |
| `ai.instructions` | `""` | eklenecek talimat |

`look.color`, `[look]` başlığı altındaki `color` demektir.

## Kullanım

| Ne | Nasıl |
|---|---|
| Sohbet | yengece tıkla ya da `clawd chat` |
| Klavye kontrolü | çift tıkla ya da `clawd control` |
| Taşı, fırlat | sürükleyip bırak |
| Menü | sağ tık |
| Uyut, kapat | `clawd sleep`, `clawd quit` |

Sohbet açılınca fare "Sor" düğmesinin üstüne gelir: yaz ve tıkla ya da `Enter`'a bas. Bunun için
masaüstünün sanal fare desteği (wlr-virtual-pointer) gerekir; KDE'de yoktur, orada fare yerinde kalır.

### Klavye kontrolü

| Tuş | Ne yapar |
|---|---|
| `←` `→` veya `A` `D` | yürü |
| `Shift` | koş |
| `Space`, `↑` veya `W` | zıpla |
| `↓` veya `S` | çömel |
| `E` | el salla |
| `Enter` | sohbeti aç |
| `Esc` | kontrolden çık |

Bu mod açıkken klavye yengeçtedir, başka pencereye yazılamaz.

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
Sohbet, "Yeni sohbet" denene, araç ya da klasör değişene veya Clawd kapatılana kadar aynı
oturumda sürer.

Varsayılan `access = "read"` ile dosya değiştirmek ve komut çalıştırmak engellenir. `agy` bu
kipte normalde sormadan ikisini de yapar; Clawd onu yalnızca kendi başlattığı oturum için geçerli
`deny` kurallarıyla çalıştırır, `agy` ayarlarına dokunmaz. `"edit"` dosya değiştirmeye izin verir,
komut çalıştırma yine kapalıdır.

## Geliştirme

    cargo test
    cargo clippy --all-targets

- `src/crab.rs`: davranış ve fizik (GTK'sız, testli)
- `src/stage.rs`: çizim
- `src/screen.rs`: her ekrandaki şeffaf katman
- `src/chat.rs`: konuşma balonu
- `src/desktop.rs`: etkin ekranı değiştirme, fareyi taşıma
- `src/ai.rs`: `claude` ve `agy` süreçleri, akış çözümü
- `src/config.rs`: ayar dosyası
- `src/i18n.rs`, `src/text/`: arayüz metinleri (yeni dil buraya eklenir)
- `src/main.rs`: ekranlar, girdi, komutlar
