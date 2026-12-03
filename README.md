<p align="center">
  <img src="assets/icon.png" width="128" height="128" alt="複数のリポジトリをV字につないだrepvixのアイコン">
</p>

# repvix

[![ビルド](https://github.com/m13yama/repvix/actions/workflows/release.yml/badge.svg)](https://github.com/m13yama/repvix/actions/workflows/release.yml)
[![リリース](https://img.shields.io/github/v/release/m13yama/repvix)](https://github.com/m13yama/repvix/releases)
[![MITライセンス](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

- repvixは、複数のGitリポジトリを一つのワークスペースとして管理するRust製のCLIである。
- リポジトリを用途別のグループに登録し、グループ単位でクローン・同期する。
- ワークスペース全体の変更状況を一覧できる。
- 選択中のマニフェストに従い、各作業ツリーを指定ブランチの先端または固定コミットにそろえる。
- 初めて使う場合は、[インストール](#install)の後に[ワークスペースの作成例](#quick-start)を参照する。
- 操作は[コマンド一覧](#commands)、詳しい設定は[利用ガイド](docs/guide.md)で確認できる。
- [マニフェストの切り替え](#manifest-commands)では、操作に使う構成を名前で選べる。

<a id="install"></a>

## インストール

- LinuxとmacOSのx86_64およびARM64に対応する。

```sh
curl -fsSL https://github.com/m13yama/repvix/releases/latest/download/install.sh | bash
```

- インストーラーは配布バイナリのSHA-256チェックサムを検証し、`~/.local/bin`に配置する。
- 実行にはGit、Bash、curl、tar、および`sha256sum`か`shasum`が必要である。
- 配布バイナリのインストールにRustや`sudo`は不要である。
- 更新時は同じコマンドを再実行する。
- シェルが`repvix`を見つけられない場合は、シェルの設定ファイルに次の行を追加する。

```sh
export PATH="$HOME/.local/bin:$PATH"
```

- ローカルのソースからビルドする場合は、Rust 1.85以降で次を実行する。

```sh
cargo install --locked --path .
```

- バージョンや配置先を指定する手順は[利用ガイドのインストール節](docs/guide.md#install)に記載している。

<a id="quick-start"></a>

## 使い始める

- 公開リポジトリのbatとfdでワークスペースを作成する例である。
- URLは利用したいリポジトリのものに置き換えられる。

```sh
mkdir my-workspace
cd my-workspace

repvix init
repvix add https://github.com/sharkdp/bat.git --group tools
repvix add https://github.com/sharkdp/fd.git --group tools
repvix clone --group tools
repvix status
```

- `add`・`import`・`clone`・`sync`は対話端末でグループ名を尋ね、スクリプトでは`--group <名前>`で指定する。
- v4.0.0以降の`repvix init`は実行したディレクトリを配置の基準とする。
- この例では`my-workspace/bat`と`my-workspace/fd`にクローンする。
- ワークスペースのコマンドは、このディレクトリとその配下で実行できる。
- 既存のリポジトリが`src/`の直下にある場合は、`src/`の親ディレクトリで次を実行する。

```sh
repvix init
repvix import src/* --group tools
```

- `import`は各リポジトリの`origin`のURLと現在のブランチを記録する。
- 別のディレクトリを基準にする場合は、初期化時に`--base-path <パス>`で指定する。
- v3.0.0と同じ`repos/`配下に配置する場合は、`repvix init --base-path repos`を使う。

<a id="commands"></a>
<a id="manifest-commands"></a>

## コマンド一覧

| コマンド | 動作 |
| --- | --- |
| `repvix init` | 空の`default`マニフェストを作成して選択する。 |
| `repvix add <URL> [--group <名前>]` | 取得元と配置先、追従するブランチを登録する。 |
| `repvix import <パス>… [--group <名前>]` | 既存の作業ツリーを登録する。 |
| `repvix remove <名前または配置先>…` | 選択中の定義から登録を解除し、作業ツリーを保持する。 |
| `repvix list` | 未クローンのリポジトリを含む登録一覧を表示する。 |
| `repvix status` | 定義と手元の作業ツリーを比較し、差分と変更状況を表示する。 |
| `repvix clone [--group <名前>]` | 未取得のリポジトリをクローンし、既存分も含めて指定リビジョンにそろえる。 |
| `repvix clone --recover [--group <名前>]` | 選択グループの全登録先が未クローンの場合に全件を準備し、失敗時は今回のクローンを取り消す。 |
| `repvix sync [--group <名前>]` | 既存の作業ツリーを指定ブランチの新しい先端または固定コミットにそろえる。 |
| `repvix manifest list` | マニフェストを一覧表示し、選択中の名前に印を付ける。 |
| `repvix manifest checkout <名前>` | 以後の操作で使うマニフェストを選択する。 |
| `repvix manifest export <新しい名前>` | 対話で保存方式を選ぶ。確認を省く場合は`--pin`でコミットを固定し、`--copy`で定義を複製する。 |
| `repvix completions bash` | Bash用の補完スクリプトを出力する。 |

<a id="configuration"></a>

## 設定

- 共有する定義は`.repvix/manifests/<名前>.yaml`に、ローカルで選択中の名前は`.repvix/state.yaml`に保存する。
- 各登録の`group`には、そのリポジトリが所属するグループ名を指定する。
- `revision.branch`にブランチ名を、`revision.commit`に`HEAD`または完全なコミットIDを指定する。
- `strict`を含む必須項目と記載例は[データ構造の仕様](docs/S001_data_structure.md)に定める。
- マニフェストの選択、別名保存、完全回復の手順は[利用ガイド](docs/guide.md#workspace-commands)に記載している。

<a id="documentation"></a>

## ドキュメント

| 番号 | マニフェスト方式の仕様書 |
| --- | --- |
| S001 | [データ構造の仕様](docs/S001_data_structure.md) |
| S002 | [ワークスペースの初期化仕様](docs/S002_initialize_repvix.md) |
| S003 | [リポジトリの登録・解除と照会の仕様](docs/S003_register_repos.md) |
| S004 | [リポジトリのクローン仕様](docs/S004_clone_repos.md) |
| S005 | [リポジトリの同期仕様](docs/S005_sync_repos.md) |
| S006 | [マニフェストの保存と切り替え](docs/S006_manage_manifests.md) |

<a id="contributing"></a>

## 開発に参加する

- 開発時のチェックとリリースの手順は[開発ガイド](CONTRIBUTING.md)に記載している。

<a id="license"></a>

## ライセンス

- 本プロジェクトには[MITライセンス](LICENSE)を適用する。
