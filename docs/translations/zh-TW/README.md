# ViewWire

[![CI](https://github.com/wireos-dev/viewwire/actions/workflows/ci.yml/badge.svg)](https://github.com/wireos-dev/viewwire/actions/workflows/ci.yml)

[English](../../../README.md) · [简体中文](../zh-CN/README.md)

> 本文譯自英文版 README。內容以英文版為準，譯文可能落後於英文版。

一個實驗性的遠端 UI 框架。App 在伺服器上以 headless（無畫面）的方式執行，把它的 UI
以場景圖（scene graph，也就是一棵由圖層組成的樹）的形式送到使用者的裝置。裝置負責
算繪圖層（layer），再把輸入送回去。網路上不串流、也不壓縮任何影片。

可以把它想成 X11 揉合了一些現代的元素，例如 GPU 加速、60fps 動畫、HDR、反鋸齒等等。

```mermaid
flowchart LR
    subgraph server["伺服器（headless）"]
        direction TB
        logic["App 邏輯"] --> widgets["Widget 與版面配置"] --> tree["場景圖"]
    end
    subgraph device["使用者的裝置"]
        direction TB
        display["顯示端<br/>在 GPU 上繪製圖層<br/>播放動畫"]
    end
    tree -- "圖層" --> display
    display -- "輸入" --> tree
```

## 為什麼

- **銳利而輕量。** 顯示端以裝置的原生解析度算繪，所以文字始終清晰，而一次變更只花幾個
  位元組，不是一整個影片影格。
- **在任何網路上都流暢。** App 只把動畫資料送出一次；顯示端依自己的時鐘播放。
- **安全。** 程式碼、資料、憑證，以及 app 用到的函式庫，都留在伺服器上。裝置只負責
  把輸出畫到螢幕上。App 送來的東西，包括文字在內，顯示端（display）都是在 GPU
  上算繪的，絕不會把它轉換成 HTML 或 JavaScript，所以不可能發生指令碼注入：
  不存在跨站指令碼攻擊（XSS）。
- **小巧的顯示端。** 就算 app 在伺服器上有好幾 GB 的資料，瀏覽器也只需要下載網頁
  顯示端，而且只下載一次：一個 WebAssembly 模組和它的 JavaScript 膠水程式碼，用
  gzip 或 zstd 壓縮後約 145 KB。所有 app 用的都是同一個，所以 app 不會增加任何
  需要下載的程式碼，只會多出它的場景圖。

更多內容見 [docs/philosophy.md](../../philosophy.md)。

## 試試看

最快的方式是 <https://demo.wireos.dev/> 上的 demo。

這個 demo 就是 [WireOS](https://github.com/wireos-dev/wireos)，它把 launcher（啟動器）和每個 app
各自跑在獨立的行程（process）裡，它們全都是 ViewWire app。想自己跑起來，請照著
[建置與執行 WireOS](https://github.com/wireos-dev/wireos/blob/main/docs/building-and-running.md) 做；它
也會一併建置這個 repository 的網頁顯示端。那些 app 放在
[builtin-apps](https://github.com/wireos-dev/builtin-apps) 和
[demo-apps](https://github.com/wireos-dev/demo-apps) 裡，它們是示範 app 怎麼寫的
最佳範例。

從另一台機器連過來時，單純的 `http://` 位址不算安全環境（secure context），所以
瀏覽器不提供 WebGPU，顯示端會退回（fall back）WebGL 2；請見
[疑難排解](../../troubleshooting.md#not-webgpu-insecure-context)。

這些 demo 在 HDR 螢幕上、用支援透過 WebGPU 顯示 HDR 的瀏覽器（例如 Chrome）來看，
效果最好：這時高光和光暈可以比白色還亮。在其他螢幕上，它們會被截成白色；如果 HDR
一直沒有開啟，請見[疑難排解](../../troubleshooting.md#hdr-off)。

## App 如何運作

App 是一個封閉的迴圈，就像在 Elm 裡一樣，只是迴圈中間隔著網路：場景圖送往使用者
裝置上的顯示端，輸入再傳回來。

```mermaid
block-beta
    columns 6
    block:server:4
        columns 4
        serverTitle["伺服器"]:4
        app("App 狀態") space:2 widgets("Widget")
        space:4
        space:3 scene("場景圖")
        space:4
        message("訊息") space:3
    end
    space
    block:device:1
        columns 1
        deviceTitle["使用者的裝置"]
        space
        space
        display("顯示端")
        space
        input("輸入")
    end
    app -- "view：build、reconcile" --> widgets
    widgets -- "圖層" --> scene
    scene -- "transaction" --> display
    display -- "使用者操作" --> input
    input -- "交給對應的 widget" --> message
    message -- "update" --> app
    classDef title fill:none,stroke:none,font-weight:bold
    class serverTitle,deviceTitle title
    style server fill:#f8fafc,stroke:#94a3b8,stroke-width:2px
    style device fill:#f8fafc,stroke:#94a3b8,stroke-width:2px
    style app fill:#dbeafe,stroke:#2563eb,stroke-width:3px,color:#111827
    style widgets fill:#d1fae5,stroke:#059669,stroke-width:3px,color:#111827
    style scene fill:#cffafe,stroke:#0891b2,stroke-width:3px,color:#111827
    style display fill:#fee2e2,stroke:#dc2626,stroke-width:3px,color:#111827
    style input fill:#fef3c7,stroke:#d97706,stroke-width:3px,color:#111827
    style message fill:#f3e8ff,stroke:#9333ea,stroke-width:3px,color:#111827
```

- **view**：app 針對自己目前的狀態，描述它的 widget（介面元件）。
- **build**、**reconcile**：第一次的描述會被建立（build）成 widget；之後的每一次
  描述則與這些 widget 調和（reconcile），只改動有差異的部分。
- **圖層**：widget 由圖層構成，圖層則組成場景圖。
- **transaction**：只有變動過的圖層會送到顯示端，由顯示端算繪並播放它們的動畫。
- **輸入**：顯示端回報指標事件，以及使用者拖曳或捲動出來的數值；這些數值顯示端
  早已在本機算繪出來了。
- **訊息**、**update**：輸入的目標 widget 會把它對應成 app 的某一種訊息，再由
  `update` 改變狀態。接著 `view` 會再執行一次。`update` 也可以請求 command，
  例如計時器，而 command 同樣會產生訊息。

訊息只留在 app 裡：顯示端收到的是圖層，送出的是輸入，對每個 app 都一樣。更多內容見
[Widgets](../../widgets.md#views) 和 [Protocol](../../protocol.md)。

## 致謝

ViewWire 的 widget 向其他 UI 框架學習，但沒有使用它們的任何程式碼。把 widget 描述成
view，再與一棵保留下來的 widget 樹調和，這個做法來自
[Xilem](https://github.com/linebender/xilem)；把 app 寫成 `update` 和 `view`
再加上單純的訊息，則來自 [iced](https://github.com/iced-rs/iced) 和
[Elm](https://elm-lang.org/)。[設計決策](../../design-decisions.md)說明了每一項
決策各自是向誰學的。

圖層模型，連同它帶樣式的圖層、transaction，以及由另一個行程依自己的時鐘播放的動畫，
是向 Apple 的 Core Animation 學來的；Core Animation 的 render server 本來就是在
app 的行程之外算繪 app 的圖層，而 ViewWire 把這道分界拉長到橫跨整個網路。其中有些想法，
例如時間軸上的關鍵影格，還可以追溯到更早的設計，例如 Flash。ViewWire 沒有使用它們
的任何程式碼。

比這一切都早得多的是 MIT 的 Project Athena：它讓學生在校園裡任何一台工作站前坐下，
都能看到同一個環境在等著自己。它的 X Window System 在一台機器上執行 app，而把 app
的 UI 顯示在另一台機器上，也為 UI 工具組帶來了「widget」這個詞。ViewWire 把這些
想法接過來，用在雲端和瀏覽器上，並保留這個詞以示致敬
（[設計決策 19](../../design-decisions.md#19-the-ui-objects-an-app-is-built-from-are-called-widgets)）。

## 進一步了解

[文件總覽](../../overview.md)列出了主要文件，從設計理念到協定，也列出了安全性、
效能等專題。各項變更記錄在[變更紀錄](../../../CHANGELOG.md)裡。

目前仍在早期開發階段：協定仍可能出現破壞性變更（breaking change）。
以 [MIT](../../../LICENSE) 授權。
