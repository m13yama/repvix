# ワークスペースの初期化仕様

## 概要

- 本書は、`repvix init`で実行ディレクトリをマニフェスト方式のワークスペースとして初期化する仕様である。
- 初期化時に`default`という空のマニフェストを作成して選択し、そのまま[リポジトリの登録](S003_register_repos.md)を始められる状態にする。

## 対象コマンド

| コマンド                         | 動作                                                                                          |
| -------------------------------- | --------------------------------------------------------------------------------------------- |
| `repvix init`                    | 実行ディレクトリを配置の基準（`.`）とし、その名前をワークスペースの表示名とする。             |
| `repvix init --name <表示名>`    | `workspace.name`に指定した表示名を記録する。                                                  |
| `repvix init --base-path <パス>` | `workspace.base_path`に指定したパスを記録し、相対パスはワークスペースルートを基準に解決する。 |

- 実行ディレクトリから表示名を取得できず、`--name`の指定もない場合は、表示名を`workspace`とする。
- 基準ディレクトリが存在しない場合は作成し、すでにあるリポジトリは`repvix import`で明示的に登録する。

## 初期状態

- `repvix init --name example`で作成する`.repvix/manifests/default.yaml`には、[マニフェスト形式v2](S001_data_structure.md#マニフェスト形式v2)の必須項目をすべて書き出す。

```yaml
version: 2
strict: false
workspace:
  name: example
  base_path: .
repos: []
```

- ローカルの`.repvix/state.yaml`には、初期マニフェストの名前を[選択状態の形式v1](S001_data_structure.md#選択状態の形式v1)で記録する。

```yaml
version: 1
active_manifest: default
```

- 初期化時はルートの`.gitignore`に`/.repvix/state.yaml`を追記する。
- 基準ディレクトリにルートのサブディレクトリを指定した場合は、そのパスも`.gitignore`に追記する。
- `.repvix/manifests/`はチームで共有するためGitの追跡対象に含める。

## 既存のワークスペースと失敗時の扱い

- 実行ディレクトリにマニフェストまたは選択状態がすでにある場合、初期化はエラーとし、既存のファイルを保持する。
- チームから受け取ったマニフェストを使い始めるときは、[`repvix manifest checkout <名前>`で対象を選択する](S006_manage_manifests.md#一覧と切り替え)。
- 書き込みに失敗した場合は、今回の初期化で作成したマニフェストと選択状態を取り消し、再実行できる状態に戻す。
