# データ構造の仕様

## 概要

- 本書はマニフェスト方式の保存形式を定義する。

## 対象コマンド

| コマンド | 対象範囲                                                         |
| -------- | ---------------------------------------------------------------- |
| 該当なし | 各コマンドが共通で読み書きするマニフェストと選択状態の保存形式。 |

## ファイルと参照関係

| ファイル                        | 保持するデータ                                                                 | 共有範囲                 |
| ------------------------------- | ------------------------------------------------------------------------------ | ------------------------ |
| `.repvix/manifests/<name>.yaml` | ワークスペース、リポジトリのグループ・取得元・配置先・リビジョン、差分の扱い。 | チームで共有可能         |
| `.repvix/state.yaml`            | 現在選択しているマニフェストの名前。                                           | 各ローカルワークスペース |

```mermaid
flowchart TD
    state[".repvix/state.yaml"]
    definition[".repvix/manifests/qa-pass.yaml"]
    repo["reposの各項目（group・url・destination・revision）"]
    state -->|"active_manifestで参照"| definition
    definition -->|"repos"| repo
```

- ワークスペースルートは、実行ディレクトリから親をたどって最初に`.repvix/manifests/`が見つかるディレクトリである。
- 定義名はファイル名から拡張子を除いた部分とし、本文には重複して保存しない。
- 名前は1〜64文字とし、ASCII小文字または数字で始め、2文字目以降ではハイフンとアンダースコアも使える。
- スナップショットは、全リポジトリの`revision.commit`に完全なコミットIDを持つマニフェストである。

## マニフェスト形式v2

- `.repvix/manifests/integration.yaml`の例では、フロントエンドとlinterがブランチ追従、APIがコミット固定である。

```yaml
version: 2
strict: true
workspace:
  name: example
  base_path: repos
repos:
  - group: application
    destination: apps/frontend
    url: https://example.org/apps/frontend.git
    revision:
      branch: main
      commit: HEAD
  - group: application
    destination: services/api
    url: https://example.org/services/api.git
    revision:
      branch: release/next
      commit: "fedcba9876543210fedcba9876543210fedcba98"
  - group: tools
    destination: tools/linter
    url: https://example.org/tools/linter.git
    revision:
      branch: develop
      commit: HEAD
```

### フィールド

- マニフェスト形式v2では、次の表に定めるすべてのフィールドを必須とする。
- `repos[]`のフィールドは登録したリポジトリごとに記載する。

| フィールド                | 型         | 内容                                                                       |
| ------------------------- | ---------- | -------------------------------------------------------------------------- |
| `version`                 | 整数       | マニフェスト形式の版を表す整数`2`。                                        |
| `strict`                  | 真偽値     | 作業ツリーとの差分を警告する場合は`false`、厳格に扱う場合は`true`。        |
| `workspace`               | マッピング | ワークスペースの定義。                                                     |
| `workspace.name`          | 文字列     | ワークスペースの表示名。                                                   |
| `workspace.base_path`     | パス文字列 | 作業ツリーの基準ディレクトリ。相対パスはワークスペースルートを基準とする。 |
| `repos`                   | 配列       | 定義に含まれるリポジトリの一覧。登録がない場合は`repos: []`。              |
| `repos[].group`           | 文字列     | リポジトリが所属する一つのグループの名前。                                 |
| `repos[].destination`     | 文字列     | 登録先との照合に使う、定義内で一意の相対パス。                             |
| `repos[].url`             | 文字列     | リポジトリの取得元。GitのリモートURLまたはローカルパス。                   |
| `repos[].revision`        | マッピング | リポジトリのリビジョン指定。                                               |
| `repos[].revision.branch` | 文字列     | 対象リポジトリのブランチ名（例：`main`）。                                 |
| `repos[].revision.commit` | 文字列     | 指定ブランチに追従する場合は`HEAD`、固定する場合は完全なコミットID。       |

### グループ

- グループ名は定義名と同じ文字・長さの制約に従う。
- マニフェストに含まれるグループは、各登録の`group`に現れる名前で決まる。
- 配置先はグループをまたいで一意とし、所属によって作業ツリーのパスは変わらない。

### 配置先とリビジョン

- `destination`は`workspace.base_path`からの相対パスであり、区切りには`/`を使う。
- `destination`の末尾のディレクトリ名はURLから導いたリポジトリ名と一致させる。
- 絶対パス、空のパス要素、`.`、`..`、定義内で重複した値は`destination`として無効である。
- `revision.branch`には`main`や`release/next`のようなGitの短いブランチ名を指定する。
- `revision.commit`の文字列`HEAD`は、同じ項目の`branch`で指定したブランチの先端を表す。
- 固定コミットは、SHA-1なら40桁、SHA-256なら64桁の小文字の16進文字列で表す。
- 短縮ID、ブランチ名、Gitタグ名は`revision.commit`の値として無効である。
- 数字だけのコミットIDも文字列として読めるよう、YAMLのコミットIDは引用符で囲む。

## 選択状態の形式v1

- 次の例は`.repvix/manifests/qa-pass.yaml`を参照するローカルの選択状態である。

```yaml
version: 1
active_manifest: qa-pass
```

| フィールド        | 型                 | 必須条件 | 内容                                             |
| ----------------- | ------------------ | -------- | ------------------------------------------------ |
| `version`         | 整数               | 必須     | 選択状態の形式の版。初版は`1`。                  |
| `active_manifest` | 文字列または`null` | 必須     | 拡張子を除いた定義名、または未選択を表す`null`。 |

- 状態ファイルの欠如も未選択を表す。
- `active_manifest`が示す定義ファイルが存在しない場合は参照切れである。

## 形式の検証

- マニフェストと選択状態はそれぞれ独立して版を持つ。
- 必須キーの省略は形式エラーとし、読み込み時に既定値を補わない。
- 未対応の版、未知または重複したキー、型の不一致は無効である。
- `revision`、`branch`、`commit`の省略・空値・`null`は無効である。
- 特別な値`HEAD`は`revision.commit`でのみ有効であり、大文字・小文字を区別する。
- `revision: none`や`commit: none`は無効である。
- `strict`にはYAMLの真偽値を使い、文字列の`"true"`や`null`は無効とする。
