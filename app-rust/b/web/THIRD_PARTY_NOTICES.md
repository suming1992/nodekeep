# Dashboard assets

## MiSans VF

This software uses MiSans VF 4.003. Copyright © 2020-2023 Beijing Xiaomi Mobile Software Co.,Ltd. All Rights Reserved.

The 96 WOFF2 subsets are unchanged from JohnsonRan’s subsetted-fonts 1.0.4 used by NodeKeep 4.0.0-beta.14. The package declares MIT, which does not establish a license for the fonts. The separate misans 4.1.0 README quotes the following terms for version 4.003. Its Apache license covers scripts. The complete agreement and authorization for redistribution of these subsets have not been verified.


[《MiSans 字体知识产权许可协议》](https://hyperos.mi.com/font-download/MiSans%E5%AD%97%E4%BD%93%E7%9F%A5%E8%AF%86%E4%BA%A7%E6%9D%83%E8%AE%B8%E5%8F%AF%E5%8D%8F%E8%AE%AE.pdf)

> 本《MiSans 字体知识产权许可协议》（以下简称“协议”）是您与小米科技有限责任公司（以下简称“小米”或“许可方”）之间有关安装、使用 MiSans 字体（以下简称“MiSans”或“MiSans 字体”）的法律协议。您在使用 MiSans 的所有或任何部分前，应接受本协议中规定的所有条款和条件。安装、使用 MiSans 的行为表示您同意接受本协议所有条款的约束。否则，请不要安装或使用 MiSans，并应立即销毁和删除所有 MiSans 字体包。
>
> 根据本协议的条款和条件，许可方在此授予您一份不可转让的、非独占的、免版税的、可撤销的、全球性的版权许可，使您依照本协议约定使用 MiSans 字体，前提是符合下列条件：
>
> - 您应在软件中特别注明使用了 MiSans 字体。
> - 您不得对 MiSans 字体或其任何单独组件进行改编或二次开发。
> - 您不得单独将 MiSans 字体或其组件对外租赁、再许可、给予、出借或进一步分发字体软件或其任何副本以及重新分发或售卖。此限制不适用于您使用 MiSans 字体创作的任何其他作品。如您使用 MiSans 字体创作宣传素材、logo、应用 App 等，您有权分发或出售该作品。

## Twemoji Mozilla

Twemoji Mozilla 0.7.0, unchanged flags subset from NodeKeep 4.0.0-beta.14, src/assets/fonts/TwemojiMozilla-flags.woff2. The embedded name table contains no license or license URL. The local release notices do not document the rights to this font or its artwork. Confirm both before redistribution.

## Heroicons 2.2.0

Outline paths from @heroicons/vue as shipped in NodeKeep 4.0.0-beta.14.

MIT License

Copyright (c) Tailwind Labs, Inc.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

## sing-box logo

The mobile proxy header uses the unchanged logo from NodeKeep 4.0.0-beta.14, commit 79e63b6, src/assets/images/sing-box.svg (local copy in app-rust/b/src/sing-box.svg). No endorsement is implied. Before release, verify permission to use and redistribute the logo, including applicable trademark terms, separately from the software license.

## Public Suffix List

Data from [publicsuffix.org](https://publicsuffix.org/list/), including private entries.
Fixed input version tldts 7.4.13, dist/es6/src/data/trie.js, SHA-256
6986b7d3c593f9a68dfa4f20528e2ad02ac1514069399de079715b046d7e9054.
Local conversion date 2026-12-29. The exact upstream list date is not encoded in that file.
The converted list expands the trie to sorted plain-text rules, preserving wildcards
and exceptions. This data is subject to the [Mozilla Public License 2.0](https://mozilla.org/MPL/2.0/).
The matching modified source is the uncompiled text file lazy/public-suffix.txt next
to this notice in the versioned assets directory, also app-rust/b/web/lazy/public-suffix.txt
in the source tree. The upstream source is available at
https://publicsuffix.org/list/public_suffix_list.dat. No tldts library code is shipped.

## 地球贴图与城市数据

地球的日间、夜间、表面与星空贴图来自 [Solar System Scope](https://www.solarsystemscope.com/textures/)，按 [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) 使用。原始四图未改动。扁平地图轮廓由表面图的绿、蓝通道差计算，对差值应用 smoothstep(0.02, 0.16)，只保留灰度遮罩，由浏览器按 2048×1024、质量 0.8 编码为 WebP。着色思路参考 Three.js webgpu_tsl_earth 示例，未引入 Three.js 运行库。

[DB-IP City Lite](https://db-ip.com/db/lite.php) 数据由 [DB-IP](https://db-ip.com/) 提供，按 [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) 使用。用户选择后获取 dbip-city-lite 当前版本并在本机解压，未随安装包分发。

## RustCrypto sha2 0.10.9

https://crates.io/crates/sha2/0.10.9 （MIT 或 Apache-2.0，按 MIT 使用）。普通 HTTP 无 SubtleCrypto 时计算同一 SHA-256 摘要。

Copyright (c) 2006-2009 Graydon Hoare
Copyright (c) 2009-2013 Mozilla Foundation
Copyright (c) 2016 Artyom Pavlov

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
