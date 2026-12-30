# Third-party notices

[NodeKeep v4.0.2](https://github.com/suming1992/nodekeep)

NodeKeep is distributed under the MIT License, see `LICENSE` in the package root. It continues
[zashboard](https://github.com/Zephyruso/zashboard), Copyright 2024 Zephyruso.
NodeKeep is an unofficial project. It is not affiliated with or endorsed by sing-box, SagerNet or Xiaomi.
This file covers the other material in the package and the data it can download.
Shared license texts are at the end.

## Earth textures

The Earth and star textures come from [Solar System Scope](https://www.solarsystemscope.com/textures/),
licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
Changes: the day, night and surface images are resized, and the surface image merges bump, roughness and cloud
data. The flat map outline `land.webp` is computed from the surface image. `background.jpg` is the unmodified
2K stars image.

## Three.js

The globe shading and the ACES tone mapping are adapted from [Three.js](https://threejs.org/) r185, including its
[WebGPU TSL Earth example](https://threejs.org/examples/webgpu_tsl_earth.html), which is based on a
[Three.js Journey](https://threejs-journey.com/lessons/earth-shaders) lesson. The Three.js library is not included.

MIT License. Copyright © 2010-2026 three.js authors

Three.js takes the tone mapping fit from [ltc_code](https://github.com/selfshadow/ltc_code):
Eric Heitz, Jonathan Dupuy, Stephen Hill and David Neubelt, *Real-Time Polygonal-Light Shading with Linearly
Transformed Cosines*, ACM Transactions on Graphics (Proceedings of ACM SIGGRAPH 2016) 35(4), 2016.
Project page: https://eheitzresearch.wordpress.com/415-2/

BSD 2-Clause License. Copyright (c) 2017, Eric Heitz, Jonathan Dupuy, Stephen Hill and David Neubelt.

## Apache ECharts

The smooth line in the charts and the node layout of the topology chart are modified JavaScript
versions of code from [Apache ECharts](https://echarts.apache.org/) 6.1.0 (`chart/line/poly` and
`chart/sankey/sankeyLayout`). The ECharts library is not included. Apache License 2.0.

> Apache ECharts
> Copyright 2017-2026 The Apache Software Foundation
>
> This product includes software developed at
> The Apache Software Foundation (https://www.apache.org/).

The layout method follows [d3-sankey](https://github.com/d3/d3-sankey).
BSD 3-Clause License. Copyright 2015, Mike Bostock

## daisyUI

Ten color themes (halloween, forest, dracula, night, dim, nord, sunset, abyss, cupcake and dark-daisyui5) use the
colors of [daisyUI](https://daisyui.com/) 5.7.8, converted to hexadecimal.

MIT License. Copyright (c) 2020 Pouya Saadeghi

## Heroicons

Outline and solid icon paths from [Heroicons](https://heroicons.com/) 2.2.0.

MIT License. Copyright (c) Tailwind Labs, Inc.

## sing-box icon

The box icon shown next to the sing-box version is a modified version of the icon of the official
[sing-box dashboard](https://github.com/SagerNet/sing-box-dashboard) (`public/favicon.svg`).
Changes: shading, highlights and shadows were added to the official shapes and the background tile was removed.
The modified version comes from zashboard.

The official repository is licensed under the GNU General Public License, version 3 or any later version,
Copyright (C) 2022 by nekohasekai, with this addition:

> In addition, no derivative work may use the name or imply association
> with this application without prior consent.

The license text is in `licenses/sing-box-LICENSE.txt`. The repository has no separate terms for the icon.
NodeKeep uses the icon and the name only to show which core it is connected to.

## Fonts

The browser downloads a font only when it is used.

### MiSans

This software uses the MiSans font. 本软件使用了 MiSans 字体。

MiSans VF 4.003. Copyright © 2020-2023 Beijing Xiaomi Mobile Software Co.,Ltd. All Rights Reserved.
The package contains the font split into 96 subsets in WOFF2 format at a fixed weight, unchanged from the npm
package [subsetted-fonts](https://github.com/JohnsonRan/subsetted-fonts) 1.0.4. NodeKeep did not alter the glyphs.
The MiSans fonts are not covered by the MIT License of NodeKeep. Please do not extract or redistribute them separately.
They are provided under the agreement below, which is also included as `licenses/MiSans-License.pdf`
([source](https://hyperos.mi.com/font-download/MiSans%E5%AD%97%E4%BD%93%E7%9F%A5%E8%AF%86%E4%BA%A7%E6%9D%83%E8%AE%B8%E5%8F%AF%E5%8D%8F%E8%AE%AE.pdf)).

```text
MiSans字体知识产权许可协议
MiSans Font Intellectual Property License Agreement
用户须知：
User Notes:
本《MiSans字体知识产权许可协议》（以下简称“协议”）是您与小米科技有限责任公司（以下简
称“小米”或“许可方”）之间有关安装、使用MiSans字体（以下简称“MiSans”或“MiSans字体”）
的法律协议。您在使用MiSans的所有或任何部分前，应接受本协议中规定的所有条款和条件。安
装、使用MiSans的行为表示您同意接受本协议所有条款的约束。否则，请不要安装和/或使用
MiSans，并应立即销毁和删除所有 MiSans 字体包。
The MiSans Font Intellectual Property License Agreement (hereinafter referred to as the
“Agreement”) is a legal agreement between You and Xiaomi Inc. (hereinafter referred to as
“Xiaomi” or “Licensor”) regarding the installation and use of MiSans fonts (hereinafter
referred to “MiSans” or “MiSans Fonts”). You shall accept all of the terms and conditions
in the Agreement before using all or any part of MiSans. By installing and using MiSans,
You agree to be bound by all of the terms of this Agreement. Otherwise, You shall not
install and/or use MiSans, and shall immediately destroy and delete all MiSans font
packages.
1．定义
1. Definition
1.1 “MiSans字体”代表许可方在本协议项下提供并明确标记为“MiSans”的字体软件，包括但不限
于以各种形式、格式及媒介存在的源代码、数据库、文档等。
1.1 “MiSans Fonts” refers to the font software clearly marked as “MiSans” that is provided
by Licensor under this Agreement, including but not limited to source code, database, and
documentation in various forms, formats, and media.
1.2 “用户”或“您”代表行使本协议授予许可的自然人、法人或非法人组织。用户应依照本协议安
装、使用MiSans。
1.2 The term “User” or “You” represents the natural person, legal person, or
unincorporated organization exercising the license granted in this Agreement. The User
shall install and use MiSans according to this Agreement.
1.3 “使用”是指安装、下载、复制、展览或以其他方式通过利用MiSans而获益的行为。
1.3 “Use” refers to the act of installing, downloading, copying, exhibiting, or otherwise
benefiting from the use of MiSans.
2．授权许可
2. Authorization and Permission
根据本协议的条款和条件，许可方在此授予您一份不可转让的、非独占的、免版税的、可撤销
的、全球性的版权许可，使您依照本协议约定使用MiSans字体，前提是符合下列条件：
According to the terms and conditions of this Agreement, Licensor hereby grants You a
non-transferable, non-exclusive, royalty-free, revocable, and global copyright license to
use the MiSans fonts in accordance with this Agreement, provided that the following
conditions are met:
1） 您应在软件中特别注明使用了 MiSans 字体。
1) You shall specifically indicate in the Software that You are using MiSans fonts.
2）您不得对 MiSans 字体或其任何单独组件进行改编或二次开发。
2) You shall not adapt or redevelop MiSans fonts or any of their individual components.
3）您不得单独将MiSans 字体或其组件对外租赁、再许可、给予、出借或进一步分发字体软件或
其任何副本以及重新分发或售卖。此限制不适用于您使用 MiSans 字体创作的任何其他作品。如
您使用 MiSans 字体创作宣传素材、logo、应用App等，您有权分发或出售该作品。
3) You shall not individually rent, sublicense, give, loan, or further distribute the MiSans
fonts or their components, or any copies thereof, nor shall you redistribute or sell them.
This restriction does not apply to any other work that You create using MiSans fonts. For
example, if You use MiSans fonts to create promotional materials, logos, applications
(Apps), etc., You shall have the right to distribute or sell that work.
4）您应在 MiSans 字体的任何副本中保留版权声明和本协议。
4) You shall retain the copyright notice and this Agreement in any copies of MiSans fonts.
5）不可将 MiSans 字体用于任何违法用途。
(5) You shall not use MiSans fonts for any illegal purposes.
3．知识产权
3. Intellectual Property Rights
MiSans字体软件及其所包含的字体以及小米授权您制作的任何副本均为小米的知识产品，本字库
软件的结构、组织和代码以及与本字库软件相关的所有信息均为小米的商业秘密。本字库软件及
其所包含的字体受《中华人民共和国著作权法》、《计算机软件保护条例》和其他知识产权法律
法规及国际公约、条约的保护。除本协议中明确的许可，小米不授予您对MiSans相关的其他知识
产权权利。
MiSans Font Software and the fonts contained therein and any copies that Xiaomi
authorizes You to make are the intellectual products of Xiaomi, and the structure,
organization, and code of this font software and all information related to this font
software are the trade secrets of Xiaomi. This font software and the fonts contained
therein are protected by the Copyright Law of the People’s Republic of China, the
Regulations on the Protection of Computer Software, and other intellectual property laws
and regulations as well as international conventions and treaties. Xiaomi does not grant
You any other intellectual property rights related to MiSans except those expressly granted
in this Agreement.
4．免责声明
4. Disclaimer
4.1 MiSans是按“原样”提供的。许可方不对本协议作出任何明示、暗示或依照法令的担保，包括
但不限于对适销性、所有权、就某一用途的适用性或不侵犯版权、专利、商标或其他权利的保证。
4.1 MiSans is provided “as is”. The Licensor makes no express, implied, or statutory
warranties with respect to this Agreement, including, but not limited to, warranties of
merchantability, ownership, fitness for a particular purpose, or non-infringement of
copyrights, patents, trademarks, or other rights.
4.2 在任何情况下，许可方及其关联公司均不对任何直接、间接、特殊、附带或间接的损害(包括
但不限于购买替代商品或服务)负责。无论根据合同理论、侵权行为(包括过失)理论、严格责任理
论或其他法律理论，因使用或无法使用 MiSans 字体，即使许可方及其关联公司已被告知存在这
种损害的可能性，而导致的任何方式的业务中断，使用数据或利润的损失，许可方及其关联公司
不承担任何责任。
4.2 In no event shall Licensor and its affiliates be liable for any direct, indirect, special,
incidental, or consequential damages (including, but not limited to, the purchase of
substitute goods or services). Whether under the contract theory, the tort (including
negligence) theory, the strict liability theory, or other legal theories, Licensor and its
affiliates shall not be liable for any form of business interruption, or loss of service data or
profits resulting from the use of or inability to use MiSans fonts, even if Licensor and its
affiliates have been advised of the possibility of such damages.
4.3 您需明确承担使用 MiSans 字体的所有责任和风险。如果无法证明 MiSans 有任何缺陷，您
将承担所有必要的服务，修复或纠正的全部费用。
4.3 You shall expressly assume all responsibility and risk for using MiSans fonts. If it
cannot be proven that MiSans is subject to any defect, You shall be responsible for all
necessary services, repairs, or rectifications at full cost.
5．许可终止。
5. License Termination
一旦您违反本协议的条款，小米随时可能终止本协议、收回授权，并要求您承担相应法律责任。
If You violate the terms of this Agreement, Xiaomi may terminate the Agreement, withdraw
the license, and hold You liable for the corresponding legal responsibility at any time.
6．适用法律与管辖。
6. Applicable Laws and Jurisdiction
本协议适用中华人民共和国的法律。如您与小米就本协议的相关问题发生争议，您与小米均有权
向北京市海淀区人民法院提起诉讼。
The Agreement shall be governed by the laws of the People’s Republic of China. In case of
any dispute between You and Xiaomi regarding this Agreement, both You and Xiaomi shall
have the right to file a lawsuit at Beijing Haidian District People’s Court.
7．一般规定。
7. General Provisions
7.1 本协议是小米与您之间有关MiSans软件及其所包含的字体的最新许可协议，它将取代先前所
有与本字库软件相关的陈述、承诺、宣传或许可协议。
7.1 This is the most recent license agreement between Xiaomi and You regarding the
MiSans Software and the fonts contained therein, and it shall supersede all prior
representations, undertakings, publicity, or license agreements relating to this font
software.
7.2 如果您对本协议有任何疑问或者希望获得有关字体授权许可的任何信息，请通过如下方式与
小米联系：
7.2 If You have any questions regarding the Agreement or wish to learn any information
regarding the licensing of the Font, please contact Xiaomi as follows:
小米科技有限责任公司
Xiaomi Inc.
地址： 北京市海淀区西二旗中路33号院小米科技园
Address: Xiaomi Campus, No. 33 Xi erqi Middle Road, Haidian District,
Beijing,100085,China
邮箱：mengfanqi@xiaomi.com
Email: mengfanqi@xiaomi.com
```

### Sarasa UI SC

[Sarasa Gothic](https://github.com/be5invis/Sarasa-Gothic) 1.0.24, SIL Open Font License 1.1.
Changes: split into 97 subsets and converted to WOFF2 by subsetted-fonts 1.0.4.

Copyright (c) 2015-2024, Renzhi Li (aka. Belleve Invis, belleve@typeof.net).
Portions Copyright (c) 2016-2020 The Inter Project Authors.
Portions Copyright (c) 2014, 2015 Adobe Systems Incorporated (http://www.adobe.com/), with Reserved Font Name 'Source'.
Portions Copyright (c) 2012 Google Inc.

### Fira Sans

Fira Sans 4.203 from [@fontsource/fira-sans](https://www.npmjs.com/package/@fontsource/fira-sans) 5.3.0,
SIL Open Font License 1.1. Changes: split by script and converted to WOFF2 and WOFF.

Copyright (c) 2012-2015, The Mozilla Foundation and Telefonica S.A.
Digitized data copyright 2012-2016, The Mozilla Foundation and Telefonica S.A.

### Noto Color Emoji Flags

[Noto Emoji](https://github.com/googlefonts/noto-emoji) 2.047, unmodified, SIL Open Font License 1.1.
Copyright 2022 Google Inc. According to the project, the flag images are in the public domain or otherwise exempt
from copyright.

### Twemoji Mozilla

[Twemoji Mozilla](https://github.com/mozilla/twemoji-colr) 0.7.0. Changes: reduced to flags and converted to WOFF2.
Font code: Copyright 2016-2018, Mozilla Foundation, Apache License 2.0.
Artwork: [Twemoji](https://github.com/twitter/twemoji), Copyright 2019 Twitter, Inc and other contributors,
licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

## DB-IP City Lite

[IP Geolocation by DB-IP](https://db-ip.com). The [DB-IP City Lite](https://db-ip.com/db/lite.php) database is
licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). It is not part of the package. The browser
downloads it from the npm package [dbip-city-lite](https://www.npmjs.com/package/dbip-city-lite) when the user asks
for it, and unpacks it locally without changing the data.

## GeoLite

This product includes GeoLite Data created by MaxMind, available from https://www.maxmind.com.
The database is not part of the package. By default the browser downloads GeoLite2 Country and GeoLite2 ASN from
[P3TERX/GeoLite.mmdb](https://github.com/P3TERX/GeoLite.mmdb), a third-party mirror. Database and Contents
Copyright (c) MaxMind, Inc. Use is subject to the
[GeoLite End User License Agreement](https://www.maxmind.com/en/geolite/eula) and
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/).

## Public Suffix List

`assets/<version>/lazy/public-suffix.txt` contains the rules of the [Public Suffix List](https://publicsuffix.org/list/), including
private entries, sorted as plain text. It was converted on 2026-12-29 from the data in tldts 7.4.13 (MIT License,
Copyright (c) 2017 Thomas Parisot, 2018 Rémi Berson). The original is at
https://publicsuffix.org/list/public_suffix_list.dat.

This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

## HTML character references

The table of HTML character names comes from the [HTML Standard](https://html.spec.whatwg.org/entities.json).
Copyright © WHATWG (Apple, Google, Mozilla, Microsoft). BSD 3-Clause License.

## Rust standard library

The WebAssembly modules contain parts of the Rust 1.101.0 standard library, commit
`4fe83d837d4fb63f0c49e9bf5c74ea07cb8ced25`, used under the MIT License.
Copyright: The Rust Project Developers (see https://thanks.rust-lang.org).
It includes dlmalloc 0.2.14 (authors: Alex Crichton) and hashbrown 0.17.1 (Copyright (c) 2016 Amanieu d'Antras),
both used under the MIT License, math code from musl libc, Copyright © 2005-2020 Rich Felker, et al. (MIT License),
and Unicode data, Copyright 1991-2024 Unicode, Inc. (Unicode License v3).

## Rust crates

These crates are dependencies of the main WebAssembly module and of the JavaScript bindings generated by
wasm-bindgen. The compiler may have removed some of them completely. Where a crate offers a choice, the license in
the heading is the one used here. Sources: `https://crates.io/crates/<name>/<version>`.

### MIT

- aho-corasick 1.1.5: Copyright (c) 2015 Andrew Gallant
- any_spawner 0.3.0: Copyright (c) 2022 Greg Johnston
- anyhow 1.0.105: no copyright line upstream; authors: David Tolnay
- async-lock 3.5.0: no copyright line upstream; authors: Stjepan Glavina
- async-once-cell 0.5.4: Copyright (c) 2023 Daniel De Graaf
- base64 0.22.1: Copyright (c) 2015 Alice Maz
- block-buffer 0.10.4: Copyright (c) 2018-2019 The RustCrypto Project Developers
- bytes 1.12.2: Copyright (c) 2018 Carl Lerche
- camino 1.2.6: no copyright line upstream; authors: Without Boats, Ashley Williams, Steve Klabnik, Rain
- cfg-if 1.0.5: Copyright (c) 2014 Alex Crichton
- codee 0.3.5: Copyright (c) 2023 Synphonyte
- config 0.15.27: Copyright (c) Individual contributors
- const-str 1.1.0: Copyright (c) 2020-2026 Nugine
- const_str_slice_concat 0.1.0: Copyright (c) 2022 Greg Johnston
- convert_case 0.6.0: Copyright (c) 2020 David Purdum
- crypto-common 0.1.7: Copyright (c) 2021 RustCrypto Developers
- digest 0.10.7: Copyright (c) 2017 Artyom Pavlov
- drain_filter_polyfill 0.1.3: no copyright line or author upstream
- either 1.19.0: Copyright (c) 2015
- either_of 0.1.9: Copyright (c) 2022 Greg Johnston
- equivalent 1.0.3: Copyright (c) 2016--2023
- erased 0.1.2: no copyright line upstream; authors: Jonathan Brouwer, Jonathan Dönszelmann
- event-listener 5.4.2: no copyright line upstream; authors: Stjepan Glavina, John Nunley
- event-listener-strategy 0.5.4: no copyright line upstream; authors: John Nunley
- form_urlencoded 1.2.3: Copyright (c) 2013-2016 The rust-url developers
- futures 0.3.34: Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors
- futures-channel 0.3.34: Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors
- futures-core 0.3.34: Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors
- futures-executor 0.3.34: Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors
- futures-io 0.3.34: Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors
- futures-sink 0.3.34: Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors
- futures-task 0.3.34: Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors
- futures-util 0.3.34: Copyright (c) 2016 Alex Crichton; Copyright (c) 2017 The Tokio Authors
- generic-array 0.14.7: Copyright (c) 2015 Bartłomiej Kamiński
- getrandom 0.4.4: Copyright (c) 2018-2026 The rust-random Project Developers; Copyright (c) 2014 The Rust Project Developers
- gloo-net 0.6.0: Copyright (c) 2019 Rust and WebAssembly Working Group
- gloo-utils 0.2.0: Copyright (c) 2019 Rust and WebAssembly Working Group
- guardian 1.3.0: Copyright (c) 2016 Jon Gjengset
- hashbrown 0.17.2: Copyright (c) 2016 Amanieu d'Antras
- html-escape 0.2.15: Copyright (c) 2020 magiclen.org (Ron Li)
- http 1.6.0: Copyright (c) 2017 http-rs authors
- hydration_context 0.3.2: Copyright (c) 2022 Greg Johnston
- idna 1.1.0: Copyright (c) 2013-2025 The rust-url developers
- idna_adapter 1.2.2: Copyright (c) The rust-url developers
- indexmap 2.15.0: Copyright (c) 2016--2017
- itertools 0.14.0: Copyright (c) 2015
- itoa 1.0.19: no copyright line upstream; authors: David Tolnay
- js-sys 0.3.107: Copyright (c) 2014 Alex Crichton
- leptos 0.8.23: Copyright (c) 2022 Greg Johnston
- leptos_config 0.8.10: Copyright (c) 2022 Greg Johnston
- leptos_dom 0.8.8: Copyright (c) 2022 Greg Johnston
- leptos_hot_reload 0.8.7: Copyright (c) 2022 Greg Johnston
- leptos_server 0.8.8: Copyright (c) 2022 Greg Johnston
- memchr 2.8.4: Copyright (c) 2015 Andrew Gallant
- next_tuple 0.1.0: Copyright (c) 2022 Greg Johnston
- oco_ref 0.2.1: Copyright (c) 2022 Greg Johnston
- or_poisoned 0.1.0: Copyright (c) 2022 Greg Johnston
- pathdiff 0.2.3: no copyright line upstream; authors: Manish Goregaokar
- percent-encoding 2.3.2: Copyright (c) 2013-2025 The rust-url developers
- pin-project 1.2.0: no copyright line or author upstream
- pin-project-lite 0.2.19: no copyright line or author upstream
- proc-macro2 1.0.107: no copyright line upstream; authors: David Tolnay, Alex Crichton
- proc-macro2-diagnostics 0.11.0: Copyright (c) 2016-2020 Sergio Benitez
- quote 1.0.47: no copyright line upstream; authors: David Tolnay
- reactive_graph 0.2.16: Copyright (c) 2022 Greg Johnston
- reactive_stores 0.4.4: Copyright (c) 2022 Greg Johnston
- regex 1.13.2: Copyright (c) 2014 The Rust Project Developers
- regex-automata 0.4.19: Copyright (c) 2014 The Rust Project Developers
- regex-syntax 0.8.12: Copyright (c) 2014 The Rust Project Developers
- rstml 0.13.1: Copyright 2020 stoically; Copyright 2023 vldm
- rustc-hash 2.1.5: no copyright line upstream; authors: The Rust Project Developers
- same-file 1.0.6: Copyright (c) 2017 Andrew Gallant
- send_wrapper 0.6.0: no copyright line upstream; authors: Thomas Keh
- serde 1.0.230: no copyright line upstream; authors: Erick Tryzelaar, David Tolnay
- serde_core 1.0.230: no copyright line upstream; authors: Erick Tryzelaar, David Tolnay
- serde_json 1.0.157: no copyright line or author upstream
- serde_qs 0.15.0: Copyright (c) 2016 Anthony Ramine; Copyright (c) 2017 Sam Scott; Copyright (c) 2017 Google Inc
- serde_spanned 1.1.3: Copyright (c) Individual contributors
- server_fn 0.8.13: Copyright (c) 2022 Greg Johnston
- sha2 0.10.9: Copyright (c) 2006-2009 Graydon Hoare; Copyright (c) 2009-2013 Mozilla Foundation; Copyright (c) 2016 Artyom Pavlov
- slab 0.4.12: Copyright (c) 2019 Carl Lerche
- smallvec 1.16.7: Copyright (c) 2018 The Servo Project Developers
- stable_deref_trait 1.2.1: Copyright (c) 2017 Robert Grosse
- syn 3.0.10: no copyright line upstream; authors: David Tolnay
- tachys 0.2.19: Copyright (c) 2022 Greg Johnston
- thiserror 1.0.69: no copyright line upstream; authors: David Tolnay
- thiserror 2.0.21: no copyright line upstream; authors: David Tolnay
- throw_error 0.3.1: Copyright (c) 2022 Greg Johnston
- toml 1.2.3+spec-1.1.0: Copyright (c) Individual contributors
- toml_datetime 1.1.3+spec-1.1.0: Copyright (c) Individual contributors
- toml_parser 1.1.7+spec-1.1.0: Copyright (c) Individual contributors
- toml_writer 1.2.0+spec-1.1.0: Copyright (c) Individual contributors
- typed-builder 0.23.2: no copyright line upstream; authors: IdanArye, Chris Morgan
- typenum 1.20.1: Copyright (c) 2014 Paho Lurie-Gregg
- unicode-segmentation 1.14.0: Copyright (c) 2015 The Rust Project Developers
- url 2.5.9: Copyright (c) 2013-2025 The rust-url developers
- utf8_iter 1.1.0: no copyright line upstream; authors: Henri Sivonen
- utf_types 1.0.0: no copyright line upstream; authors: Henri Sivonen
- walkdir 2.5.1: Copyright (c) 2015 Andrew Gallant
- wasm-bindgen 0.2.130: Copyright (c) 2014 Alex Crichton
- wasm-bindgen-futures 0.4.80: Copyright (c) 2014 Alex Crichton
- wasm-bindgen-shared 0.2.130: Copyright (c) 2014 Alex Crichton
- wasm-streams 0.5.0: no copyright line upstream; authors: Mattias Buelens
- wasm_split_helpers 0.2.3: no copyright line upstream; authors: Greg Johnston, Jeremy Maitin-Shepard, Martin Molzer
- web-sys 0.3.107: Copyright (c) 2014 Alex Crichton
- winnow 1.0.5: no copyright line or author upstream
- zmij 1.0.23: no copyright line upstream; authors: David Tolnay

### Unicode-3.0

- icu_collections 2.4.0: Copyright © 2020-2024 Unicode, Inc
- icu_locale_core 2.4.0: Copyright © 2020-2024 Unicode, Inc
- icu_normalizer 2.4.0: Copyright © 2020-2024 Unicode, Inc
- icu_normalizer_data 2.4.0: Copyright © 2020-2024 Unicode, Inc
- icu_properties 2.4.0: Copyright © 2020-2024 Unicode, Inc
- icu_properties_data 2.4.0: Copyright © 2020-2024 Unicode, Inc
- icu_provider 2.4.0: Copyright © 2020-2024 Unicode, Inc
- litemap 0.8.3: Copyright © 2020-2024 Unicode, Inc
- potential_utf 0.1.6: Copyright © 2020-2024 Unicode, Inc
- tinystr 0.8.5: Copyright © 2020-2024 Unicode, Inc
- writeable 0.6.4: Copyright © 2020-2024 Unicode, Inc
- yoke 0.8.4: Copyright © 2020-2024 Unicode, Inc
- zerofrom 0.1.8: Copyright © 2020-2024 Unicode, Inc
- zerotrie 0.2.5: Copyright © 2020-2024 Unicode, Inc
- zerovec 0.11.9: Copyright © 2020-2024 Unicode, Inc

### Zlib

- const_format 0.2.37: Copyright (c) 2020 Matias Rodriguez
- konst 0.2.20: Copyright (c) 2021 Matias Rodriguez
- konst_macro_rules 0.2.19: Copyright (c) 2021 Matias Rodriguez
- slotmap 1.1.1: Copyright (c) 2021 Orson Peters

### Apache-2.0

- prost 0.14.6: no copyright line upstream; authors: Dan Burkert, Lucio Franco, Casper Meijn, Tokio Contributors

### MIT and Unicode-3.0

- unicode-ident 1.0.27: Copyright © 1991-2023 Unicode, Inc

### BSL-1.0

- xxhash-rust 0.8.21: no copyright line upstream; authors: Douman

## License texts

### MIT License

```text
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
```

### BSD 3-Clause License (d3-sankey)

```text
Redistribution and use in source and binary forms, with or without modification,
are permitted provided that the following conditions are met:

* Redistributions of source code must retain the above copyright notice, this
  list of conditions and the following disclaimer.

* Redistributions in binary form must reproduce the above copyright notice,
  this list of conditions and the following disclaimer in the documentation
  and/or other materials provided with the distribution.

* Neither the name of the author nor the names of contributors may be used to
  endorse or promote products derived from this software without specific prior
  written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR
ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON
ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### BSD 3-Clause License (WHATWG)

```text
Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its
   contributors may be used to endorse or promote products derived from
   this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### BSD 2-Clause License (ltc_code)

```text
Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

* If you use (or adapt) the source code in your own work, please include a 
  reference to the paper:

  Real-Time Polygonal-Light Shading with Linearly Transformed Cosines.
  Eric Heitz, Jonathan Dupuy, Stephen Hill and David Neubelt.
  ACM Transactions on Graphics (Proceedings of ACM SIGGRAPH 2016) 35(4), 2016.
  Project page: https://eheitzresearch.wordpress.com/415-2/

* Redistributions of source code must retain the above copyright notice, this
  list of conditions and the following disclaimer.

* Redistributions in binary form must reproduce the above copyright notice,
  this list of conditions and the following disclaimer in the documentation
  and/or other materials provided with the distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### SIL Open Font License 1.1

```text
SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007
-----------------------------------------------------------

PREAMBLE
The goals of the Open Font License (OFL) are to stimulate worldwide
development of collaborative font projects, to support the font creation
efforts of academic and linguistic communities, and to provide a free and
open framework in which fonts may be shared and improved in partnership
with others.

The OFL allows the licensed fonts to be used, studied, modified and
redistributed freely as long as they are not sold by themselves. The
fonts, including any derivative works, can be bundled, embedded,
redistributed and/or sold with any software provided that any reserved
names are not used by derivative works. The fonts and derivatives,
however, cannot be released under any other type of license. The
requirement for fonts to remain under this license does not apply
to any document created using the fonts or their derivatives.

DEFINITIONS
"Font Software" refers to the set of files released by the Copyright
Holder(s) under this license and clearly marked as such. This may
include source files, build scripts and documentation.

"Reserved Font Name" refers to any names specified as such after the
copyright statement(s).

"Original Version" refers to the collection of Font Software components as
distributed by the Copyright Holder(s).

"Modified Version" refers to any derivative made by adding to, deleting,
or substituting -- in part or in whole -- any of the components of the
Original Version, by changing formats or by porting the Font Software to a
new environment.

"Author" refers to any designer, engineer, programmer, technical
writer or other person who contributed to the Font Software.

PERMISSION & CONDITIONS
Permission is hereby granted, free of charge, to any person obtaining
a copy of the Font Software, to use, study, copy, merge, embed, modify,
redistribute, and sell modified and unmodified copies of the Font
Software, subject to the following conditions:

1) Neither the Font Software nor any of its individual components,
in Original or Modified Versions, may be sold by itself.

2) Original or Modified Versions of the Font Software may be bundled,
redistributed and/or sold with any software, provided that each copy
contains the above copyright notice and this license. These can be
included either as stand-alone text files, human-readable headers or
in the appropriate machine-readable metadata fields within text or
binary files as long as those fields can be easily viewed by the user.

3) No Modified Version of the Font Software may use the Reserved Font
Name(s) unless explicit written permission is granted by the corresponding
Copyright Holder. This restriction only applies to the primary font name as
presented to the users.

4) The name(s) of the Copyright Holder(s) or the Author(s) of the Font
Software shall not be used to promote, endorse or advertise any
Modified Version, except to acknowledge the contribution(s) of the
Copyright Holder(s) and the Author(s) or with their explicit written
permission.

5) The Font Software, modified or unmodified, in part or in whole,
must be distributed entirely under this license, and must not be
distributed under any other license. The requirement for fonts to
remain under this license does not apply to any document created
using the Font Software.

TERMINATION
This license becomes null and void if any of the above conditions are
not met.

DISCLAIMER
THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT
OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL THE
COPYRIGHT HOLDER BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL
DAMAGES, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM
OTHER DEALINGS IN THE FONT SOFTWARE.
```

### Zlib License

```text
This software is provided 'as-is', without any express or implied warranty. In
no event will the authors be held liable for any damages arising from the use of
this software.

Permission is granted to anyone to use this software for any purpose, including
commercial applications, and to alter it and redistribute it freely, subject to
the following restrictions:

 1. The origin of this software must not be misrepresented; you must not claim
    that you wrote the original software. If you use this software in a product,
    an acknowledgment in the product documentation would be appreciated but is
    not required.

 2. Altered source versions must be plainly marked as such, and must not be
    misrepresented as being the original software.

 3. This notice may not be removed or altered from any source distribution.
```

### Unicode License v3

```text
UNICODE LICENSE V3

COPYRIGHT AND PERMISSION NOTICE

Copyright © 2020-2024 Unicode, Inc.

NOTICE TO USER: Carefully read the following legal agreement. BY
DOWNLOADING, INSTALLING, COPYING OR OTHERWISE USING DATA FILES, AND/OR
SOFTWARE, YOU UNEQUIVOCALLY ACCEPT, AND AGREE TO BE BOUND BY, ALL OF THE
TERMS AND CONDITIONS OF THIS AGREEMENT. IF YOU DO NOT AGREE, DO NOT
DOWNLOAD, INSTALL, COPY, DISTRIBUTE OR USE THE DATA FILES OR SOFTWARE.

Permission is hereby granted, free of charge, to any person obtaining a
copy of data files and any associated documentation (the "Data Files") or
software and any associated documentation (the "Software") to deal in the
Data Files or Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, and/or sell
copies of the Data Files or Software, and to permit persons to whom the
Data Files or Software are furnished to do so, provided that either (a)
this copyright and permission notice appear with all copies of the Data
Files or Software, or (b) this copyright and permission notice appear in
associated Documentation.

THE DATA FILES AND SOFTWARE ARE PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF
THIRD PARTY RIGHTS.

IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS NOTICE
BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL DAMAGES,
OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,
WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,
ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THE DATA
FILES OR SOFTWARE.

Except as contained in this notice, the name of a copyright holder shall
not be used in advertising or otherwise to promote the sale, use or other
dealings in these Data Files or Software without prior written
authorization of the copyright holder.

SPDX-License-Identifier: Unicode-3.0

—

Portions of ICU4X may have been adapted from ICU4C and/or ICU4J.
ICU 1.8.1 to ICU 57.1 © 1995-2016 International Business Machines Corporation and others.
```

### Boost Software License 1.0

```text
Boost Software License - Version 1.0 - August 17th, 2003

Permission is hereby granted, free of charge, to any person or organization
obtaining a copy of the software and accompanying documentation covered by
this license (the "Software") to use, reproduce, display, distribute,
execute, and transmit the Software, and to prepare derivative works of the
Software, and to permit third-parties to whom the Software is furnished to
do so, all subject to the following:

The copyright notices in the Software and this entire statement, including
the above license grant, this restriction and the following disclaimer,
must be included in all copies of the Software, in whole or in part, and
all derivative works of the Software, unless such copies or derivative
works are solely in the form of machine-executable object code generated by
a source language processor.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE, TITLE AND NON-INFRINGEMENT. IN NO EVENT
SHALL THE COPYRIGHT HOLDERS OR ANYONE DISTRIBUTING THE SOFTWARE BE LIABLE
FOR ANY DAMAGES OR OTHER LIABILITY, WHETHER IN CONTRACT, TORT OR OTHERWISE,
ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
```

### Apache License 2.0

```text
Apache License
                           Version 2.0, January 2004
                        http://www.apache.org/licenses/

   TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION

   1. Definitions.

      "License" shall mean the terms and conditions for use, reproduction,
      and distribution as defined by Sections 1 through 9 of this document.

      "Licensor" shall mean the copyright owner or entity authorized by
      the copyright owner that is granting the License.

      "Legal Entity" shall mean the union of the acting entity and all
      other entities that control, are controlled by, or are under common
      control with that entity. For the purposes of this definition,
      "control" means (i) the power, direct or indirect, to cause the
      direction or management of such entity, whether by contract or
      otherwise, or (ii) ownership of fifty percent (50%) or more of the
      outstanding shares, or (iii) beneficial ownership of such entity.

      "You" (or "Your") shall mean an individual or Legal Entity
      exercising permissions granted by this License.

      "Source" form shall mean the preferred form for making modifications,
      including but not limited to software source code, documentation
      source, and configuration files.

      "Object" form shall mean any form resulting from mechanical
      transformation or translation of a Source form, including but
      not limited to compiled object code, generated documentation,
      and conversions to other media types.

      "Work" shall mean the work of authorship, whether in Source or
      Object form, made available under the License, as indicated by a
      copyright notice that is included in or attached to the work
      (an example is provided in the Appendix below).

      "Derivative Works" shall mean any work, whether in Source or Object
      form, that is based on (or derived from) the Work and for which the
      editorial revisions, annotations, elaborations, or other modifications
      represent, as a whole, an original work of authorship. For the purposes
      of this License, Derivative Works shall not include works that remain
      separable from, or merely link (or bind by name) to the interfaces of,
      the Work and Derivative Works thereof.

      "Contribution" shall mean any work of authorship, including
      the original version of the Work and any modifications or additions
      to that Work or Derivative Works thereof, that is intentionally
      submitted to Licensor for inclusion in the Work by the copyright owner
      or by an individual or Legal Entity authorized to submit on behalf of
      the copyright owner. For the purposes of this definition, "submitted"
      means any form of electronic, verbal, or written communication sent
      to the Licensor or its representatives, including but not limited to
      communication on electronic mailing lists, source code control systems,
      and issue tracking systems that are managed by, or on behalf of, the
      Licensor for the purpose of discussing and improving the Work, but
      excluding communication that is conspicuously marked or otherwise
      designated in writing by the copyright owner as "Not a Contribution."

      "Contributor" shall mean Licensor and any individual or Legal Entity
      on behalf of whom a Contribution has been received by Licensor and
      subsequently incorporated within the Work.

   2. Grant of Copyright License. Subject to the terms and conditions of
      this License, each Contributor hereby grants to You a perpetual,
      worldwide, non-exclusive, no-charge, royalty-free, irrevocable
      copyright license to reproduce, prepare Derivative Works of,
      publicly display, publicly perform, sublicense, and distribute the
      Work and such Derivative Works in Source or Object form.

   3. Grant of Patent License. Subject to the terms and conditions of
      this License, each Contributor hereby grants to You a perpetual,
      worldwide, non-exclusive, no-charge, royalty-free, irrevocable
      (except as stated in this section) patent license to make, have made,
      use, offer to sell, sell, import, and otherwise transfer the Work,
      where such license applies only to those patent claims licensable
      by such Contributor that are necessarily infringed by their
      Contribution(s) alone or by combination of their Contribution(s)
      with the Work to which such Contribution(s) was submitted. If You
      institute patent litigation against any entity (including a
      cross-claim or counterclaim in a lawsuit) alleging that the Work
      or a Contribution incorporated within the Work constitutes direct
      or contributory patent infringement, then any patent licenses
      granted to You under this License for that Work shall terminate
      as of the date such litigation is filed.

   4. Redistribution. You may reproduce and distribute copies of the
      Work or Derivative Works thereof in any medium, with or without
      modifications, and in Source or Object form, provided that You
      meet the following conditions:

      (a) You must give any other recipients of the Work or
          Derivative Works a copy of this License; and

      (b) You must cause any modified files to carry prominent notices
          stating that You changed the files; and

      (c) You must retain, in the Source form of any Derivative Works
          that You distribute, all copyright, patent, trademark, and
          attribution notices from the Source form of the Work,
          excluding those notices that do not pertain to any part of
          the Derivative Works; and

      (d) If the Work includes a "NOTICE" text file as part of its
          distribution, then any Derivative Works that You distribute must
          include a readable copy of the attribution notices contained
          within such NOTICE file, excluding those notices that do not
          pertain to any part of the Derivative Works, in at least one
          of the following places: within a NOTICE text file distributed
          as part of the Derivative Works; within the Source form or
          documentation, if provided along with the Derivative Works; or,
          within a display generated by the Derivative Works, if and
          wherever such third-party notices normally appear. The contents
          of the NOTICE file are for informational purposes only and
          do not modify the License. You may add Your own attribution
          notices within Derivative Works that You distribute, alongside
          or as an addendum to the NOTICE text from the Work, provided
          that such additional attribution notices cannot be construed
          as modifying the License.

      You may add Your own copyright statement to Your modifications and
      may provide additional or different license terms and conditions
      for use, reproduction, or distribution of Your modifications, or
      for any such Derivative Works as a whole, provided Your use,
      reproduction, and distribution of the Work otherwise complies with
      the conditions stated in this License.

   5. Submission of Contributions. Unless You explicitly state otherwise,
      any Contribution intentionally submitted for inclusion in the Work
      by You to the Licensor shall be under the terms and conditions of
      this License, without any additional terms or conditions.
      Notwithstanding the above, nothing herein shall supersede or modify
      the terms of any separate license agreement you may have executed
      with Licensor regarding such Contributions.

   6. Trademarks. This License does not grant permission to use the trade
      names, trademarks, service marks, or product names of the Licensor,
      except as required for reasonable and customary use in describing the
      origin of the Work and reproducing the content of the NOTICE file.

   7. Disclaimer of Warranty. Unless required by applicable law or
      agreed to in writing, Licensor provides the Work (and each
      Contributor provides its Contributions) on an "AS IS" BASIS,
      WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or
      implied, including, without limitation, any warranties or conditions
      of TITLE, NON-INFRINGEMENT, MERCHANTABILITY, or FITNESS FOR A
      PARTICULAR PURPOSE. You are solely responsible for determining the
      appropriateness of using or redistributing the Work and assume any
      risks associated with Your exercise of permissions under this License.

   8. Limitation of Liability. In no event and under no legal theory,
      whether in tort (including negligence), contract, or otherwise,
      unless required by applicable law (such as deliberate and grossly
      negligent acts) or agreed to in writing, shall any Contributor be
      liable to You for damages, including any direct, indirect, special,
      incidental, or consequential damages of any character arising as a
      result of this License or out of the use or inability to use the
      Work (including but not limited to damages for loss of goodwill,
      work stoppage, computer failure or malfunction, or any and all
      other commercial damages or losses), even if such Contributor
      has been advised of the possibility of such damages.

   9. Accepting Warranty or Additional Liability. While redistributing
      the Work or Derivative Works thereof, You may choose to offer,
      and charge a fee for, acceptance of support, warranty, indemnity,
      or other liability obligations and/or rights consistent with this
      License. However, in accepting such obligations, You may act only
      on Your own behalf and on Your sole responsibility, not on behalf
      of any other Contributor, and only if You agree to indemnify,
      defend, and hold each Contributor harmless for any liability
      incurred by, or claims asserted against, such Contributor by reason
      of your accepting any such warranty or additional liability.

   END OF TERMS AND CONDITIONS

   APPENDIX: How to apply the Apache License to your work.

      To apply the Apache License to your work, attach the following
      boilerplate notice, with the fields enclosed by brackets "[]"
      replaced with your own identifying information. (Don't include
      the brackets!)  The text should be enclosed in the appropriate
      comment syntax for the file format. We also recommend that a
      file or class name and description of purpose be included on the
      same "printed page" as the copyright notice for easier
      identification within third-party archives.

   Copyright 2021-present DSRKafuU (Linus Zhang)

   Licensed under the Apache License, Version 2.0 (the "License");
   you may not use this file except in compliance with the License.
   You may obtain a copy of the License at

       http://www.apache.org/licenses/LICENSE-2.0

   Unless required by applicable law or agreed to in writing, software
   distributed under the License is distributed on an "AS IS" BASIS,
   WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
   See the License for the specific language governing permissions and
   limitations under the License.
```
