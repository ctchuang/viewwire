# ViewWire

[![CI](https://github.com/wireos-dev/viewwire/actions/workflows/ci.yml/badge.svg)](https://github.com/wireos-dev/viewwire/actions/workflows/ci.yml)

[English](../../../README.md) · [繁體中文](../zh-TW/README.md)

> 本文译自英文版 README。内容以英文版为准，译文可能落后于英文版。

一个实验性的远程 UI 框架。App 以 headless（无界面）方式运行在服务器上，把它的 UI
作为场景图（scene graph，即一棵由图层构成的树）发送到用户的设备。设备负责渲染图层
（layer），并把输入传回去。网络上既不传输视频流，也不压缩任何视频。

可以把它看作融入了现代元素的 X11，比如 GPU 加速、60fps 动画、HDR、抗锯齿等等。

```mermaid
flowchart LR
    subgraph server["服务器（headless）"]
        direction TB
        logic["App 逻辑"] --> widgets["Widget 与布局"] --> tree["场景图"]
    end
    subgraph device["用户的设备"]
        direction TB
        display["显示端<br/>在 GPU 上绘制图层<br/>播放动画"]
    end
    tree -- "图层" --> display
    display -- "输入" --> tree
```

## 为什么

- **清晰而轻量。** 显示端按设备的原生分辨率渲染，所以文字始终锐利，而一次改动只占几个字节，
  而不是一整帧视频。
- **在任何网络上都流畅。** App 只把动画数据发送一次；显示端按自己的时钟播放。
- **安全。** 代码、数据、凭据以及 app 用到的库，都留在服务器上。设备只负责把输出
  画到屏幕上。App 发来的内容，包括文字在内，显示端（display）都是在 GPU 上渲染的，
  绝不会把它转换成 HTML 或 JavaScript，所以不可能发生脚本注入：不存在跨站脚本
  攻击（XSS）。
- **小巧的显示端。** 即使 app 在服务器上有好几 GB 的数据，浏览器也只需要下载网页
  显示端，而且只下载一次：一个 WebAssembly 模块及其 JavaScript 胶水代码，用 gzip
  或 zstd 压缩后约 145 KB。所有 app 用的都是同一个，所以 app 不会增加任何需要
  下载的代码，只多出它的场景图。

更多内容见 [docs/philosophy.md](../../philosophy.md)。

## 试一试

最快的办法是 <https://demo.wireos.dev/> 上的演示。

这个演示就是 [WireOS](https://github.com/wireos-dev/wireos)，它把 launcher（启动器）和每个 app
各自运行在独立的进程里，它们全都是 ViewWire app。想自己运行它，请按
[构建与运行 WireOS](https://github.com/wireos-dev/wireos/blob/main/docs/building-and-running.md) 操作；它
也会一并构建本仓库的网页显示端。这些 app 位于
[builtin-apps](https://github.com/wireos-dev/builtin-apps) 和
[demo-apps](https://github.com/wireos-dev/demo-apps)，它们是了解 app 怎么写的
最好的例子。

从另一台机器访问时，普通的 `http://` 地址不属于安全上下文（secure context），所以
浏览器不提供 WebGPU，显示端会回退（fall back）到 WebGL 2；参见
[故障排查](../../troubleshooting.md#not-webgpu-insecure-context)。

这些演示在 HDR 屏幕上、用支持通过 WebGPU 显示 HDR 的浏览器（比如 Chrome）观看，
效果最好：这时高光和辉光可以比白色更亮。在其他屏幕上，它们会被截断为白色；如果 HDR
一直没有开启，参见[故障排查](../../troubleshooting.md#hdr-off)。

## App 如何工作

App 是一个闭环，和 Elm 里一样，只是环的中间隔着网络：场景图发往用户设备上的显示端，
输入再传回来。

```mermaid
block-beta
    columns 6
    block:server:4
        columns 4
        serverTitle["服务器"]:4
        app("App 状态") space:2 widgets("Widget")
        space:4
        space:3 scene("场景图")
        space:4
        message("消息") space:3
    end
    space
    block:device:1
        columns 1
        deviceTitle["用户的设备"]
        space
        space
        display("显示端")
        space
        input("输入")
    end
    app -- "view：build、reconcile" --> widgets
    widgets -- "图层" --> scene
    scene -- "transaction" --> display
    display -- "用户操作" --> input
    input -- "交给对应的 widget" --> message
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

- **view**：app 针对自己当前的状态，描述它的 widget（界面组件）。
- **build**、**reconcile**：第一次的描述会被构建（build）成 widget；此后的每一次
  描述则与这些 widget 进行协调（reconcile），只改动有差异的部分。
- **图层**：widget 由图层构成，图层又组成场景图。
- **transaction**：只有发生变化的图层才会发送给显示端，显示端渲染它们，并播放
  它们的动画。
- **输入**：显示端上报指针事件，以及用户拖动或滚动得到的数值；这些数值显示端早已
  在本地渲染出来了。
- **消息**、**update**：输入的目标 widget 把它映射成 app 的某一种消息，再由
  `update` 修改状态。随后 `view` 再运行一次。`update` 还可以请求 command，
  比如定时器，而 command 同样会产生消息。

消息只留在 app 内部：显示端接收的是图层，发送的是输入，对每个 app 都一样。更多内容见
[Widgets](../../widgets.md#views) 和 [Protocol](../../protocol.md)。

## 致谢

ViewWire 的 widget 借鉴了其他 UI 框架，但没有使用它们的任何代码。把 widget 描述为
view，再与一棵保留下来的 widget 树进行协调，这一做法沿袭自
[Xilem](https://github.com/linebender/xilem)；把 app 写成 `update` 和 `view`
加上普通的消息，则沿袭自 [iced](https://github.com/iced-rs/iced) 和
[Elm](https://elm-lang.org/)。[设计决策](../../design-decisions.md)里说明了每一项
决策分别借鉴了什么。

图层模型，包括带样式的图层、transaction，以及由另一个进程按自己的时钟播放的动画，
借鉴自 Apple 的 Core Animation；Core Animation 的 render server 本来就是在 app
的进程之外渲染 app 的图层，ViewWire 则把这道分界拉长到了网络的两端。其中一些想法，比如
时间轴上的关键帧，还可以追溯到更早的设计，比如 Flash。ViewWire 没有使用它们的
任何代码。

比这一切都早得多的是 MIT 的 Project Athena：它让学生在校园里任何一台工作站前坐下，
都能看到同一个环境在等着自己。它的 X Window System 在一台机器上运行 app，而把 app
的 UI 显示在另一台机器上，还给 UI 工具包带来了“widget”这个词。ViewWire 把这些
想法接过来，用于云端和浏览器，并保留这个词以示敬意
（[设计决策 19](../../design-decisions.md#19-the-ui-objects-an-app-is-built-from-are-called-widgets)）。

## 了解更多

[文档总览](../../overview.md)列出了主要文档，从设计理念到协议，也列出了安全性、
性能等专题。各项变更记录在[更新日志](../../../CHANGELOG.md)中。

目前仍处于早期开发阶段：协议仍可能出现破坏性变更（breaking change）。
以 [MIT](../../../LICENSE) 许可证发布。
