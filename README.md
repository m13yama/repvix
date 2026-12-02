<p align="center">
  <img src="assets/icon.png" width="128" height="128" alt="複数のリポジトリをV字につないだrepvixのアイコン">
</p>

# repvix

[![ビルド](https://github.com/m13yama/repvix/actions/workflows/release.yml/badge.svg)](https://github.com/m13yama/repvix/actions/workflows/release.yml)
[![リリース](https://img.shields.io/github/v/release/m13yama/repvix)](https://github.com/m13yama/repvix/releases)
[![MITライセンス](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

- repvixは、複数のGitリポジトリを一つのワークスペースとして管理するRust製のCLIである。
- リポジトリをクローンし、それぞれに指定したブランチを準備する。
- ワークスペース全体の変更状況を一覧できる。
- 更新やブランチ切替を全リポジトリで一括して行える。
- 初めて使う場合は、[インストール](#install)の後に[ワークスペースの作成例](#quick-start)を参照する。
- 操作は[コマンド一覧](#commands)、詳しい設定は[利用ガイド](docs/guide.md)で確認できる。
- 設計中の[マニフェストの切り替え](#manifest-commands)では、操作に使う構成を名前で選べる。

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
repvix add https://github.com/sharkdp/bat.git
repvix add https://github.com/sharkdp/fd.git
repvix clone
repvix status
```

- この手順で`repvix.yaml`が作成され、各リポジトリが`repos/bat`と`repos/fd`に配置される。
- ワークスペースのコマンドは、このディレクトリとその配下で実行できる。
- 既存のローカルリポジトリをまとめて登録する場合は、`repvix.yaml`がまだ存在しないディレクトリで、リポジトリ群の親ディレクトリを指定する。

```sh
repvix init --base-path /path/to/existing/repos
repvix import --regex '.*'
```

- `import`は各リポジトリの`origin`のURLと現在のブランチを記録する。

<a id="commands"></a>
<a id="manifest-commands"></a>

## コマンド一覧

| コマンド                                     | 動作                                                                                                          |
| -------------------------------------------- | ------------------------------------------------------------------------------------------------------------- |
| `repvix list`                                | 登録されたリポジトリを一覧表示する。マニフェスト方式では選択中の定義が対象となる。                            |
| `repvix status`                              | 各作業ツリーの状態を表示する。マニフェスト方式では選択中の定義と手元の差分も表示する。                        |
| `repvix clone`                               | 未取得のリポジトリをクローンし、設定したブランチを準備する。                                                  |
| `repvix sync`                                | 各リポジトリで`git pull`を実行する。                                                                          |
| `repvix sync --rebase`（廃止予定）           | 現行版では各リポジトリで`git pull --rebase`を実行する。                                                       |
| `repvix branch feature/login`（廃止予定）    | 全リポジトリで`feature/login`を作成して切り替える。                                                           |
| `repvix checkout main`（廃止予定）           | 全リポジトリで既存の`main`に切り替える。                                                                      |
| `repvix exec -- cargo test`（廃止予定）      | 全リポジトリで`cargo test`を実行する。                                                                        |
| `repvix command <サブコマンド>`（廃止予定）  | 現行版では名前付きコマンドを追加・一覧表示・削除する。                                                        |
| `repvix run <名前>`（廃止予定）              | 現行版では保存済みのコマンドを各リポジトリで実行する。                                                        |
| `repvix remove bat`                          | `bat`の登録を解除する。マニフェスト方式では選択中の定義だけを更新し、作業ツリーと他のマニフェストを保持する。 |
| `repvix manifest list`（未実装）             | 利用できるマニフェスト名を一覧表示し、選択中の名前に印を付ける。                                              |
| `repvix manifest export qa-pass`（未実装）   | 選択中の定義を`qa-pass`として別名保存する。対話端末では各リポジトリを現在のコミットに固定するかを尋ねる。     |
| `repvix manifest checkout qa-pass`（未実装） | `manifests/qa-pass.yaml`を、以後の操作で使うマニフェストに選ぶ。                                              |

- マニフェスト方式では、[保存した構成を選択](docs/S006_manage_manifests.md#一覧と切り替え)し、[`repvix clone`](docs/S004_clone_repos.md)または[`repvix sync`](docs/S005_sync_repos.md)で作業ツリーに適用する。
- 現行版のオプションは`repvix --help`または`repvix <command> --help`で確認できる。

<a id="configuration"></a>

## 設定

- 現行版の`repvix.yaml`にはリポジトリ、配置先、任意のブランチ、再利用するコマンドを記録する。
- `workspace.base_path`には、クローンの基準ディレクトリを設定ファイルからの相対パスまたは絶対パスで指定する。
- `add --path tools`を指定すると、配置先は`<base_path>/tools/<repository-name>`となる。
- `add --branch develop`は、`repvix clone`で準備するブランチを保存する。
- `clone`は既存のリポジトリでも設定済みのブランチに切り替えるが、フェッチやプルは行わない。
- ブランチの指定がない既存のリポジトリでは、現在のブランチを維持する。
- `repvix branch <ブランチ名>`と`repvix checkout <ブランチ名>`は各リポジトリの作業ブランチを切り替え、保存済みの設定を維持する。
- YAMLの例、インポートのオプション、コマンドの保存、Bash補完の設定は[利用ガイド](docs/guide.md)に記載している。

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
