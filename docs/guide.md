# 利用ガイド

- 本書は`repvix.yaml`を使用する現行版の操作を扱う。
- 初めてワークスペースを作る手順は[READMEの「使い始める」](../README.md#quick-start)に記載している。

<a id="install"></a>

## インストール

- LinuxまたはmacOS（x86_64、ARM64）に最新版をインストールする。

```sh
curl -fsSL https://github.com/m13yama/repvix/releases/latest/download/install.sh | bash
```

- インストーラーは配布バイナリのSHA-256チェックサムを検証し、`~/.local/bin`に配置する。
- 配布バイナリの導入にRustや`sudo`は不要である。
- Linux用のバイナリはmuslで静的リンクされている。
- インストールにはBash、curl、tar、および`sha256sum`（Linux）か`shasum`（macOS）が必要である。
- repvixの利用にはGitが必要である。
- `~/.local/bin`が`PATH`に含まれていない場合は、シェルの設定ファイルに次の行を追加する。

```sh
export PATH="$HOME/.local/bin:$PATH"
```

- 更新時はインストーラーを再実行する。
- バージョンは`--version`、配置先は`--install-dir`で指定する。

```sh
curl -fsSL https://github.com/m13yama/repvix/releases/latest/download/install.sh \
  | bash -s -- --version v1.2.0 --install-dir "$HOME/bin"
```

- バージョンと配置先は、`bash`の環境変数`REPVIX_VERSION`と`REPVIX_INSTALL_DIR`でも指定できる。
- インストーラーのオプションは、上の例の`bash -s --`に`--help`を渡すと確認できる。
- インストーラーを利用するには[リリース手順](../CONTRIBUTING.md#publishing-a-release)で配布ファイルが公開されている必要がある。
- 当初のv1.0.0とv1.1.0には配布バイナリとインストーラーが含まれていない。
- ローカルのソースからビルドする場合は、Rust 1.85以降で次を実行する。

```sh
cargo install --locked --path .
```

<a id="path-model"></a>

## リポジトリの配置先

- `workspace.base_path`はクローンの基準ディレクトリである。
- `workspace.base_path`には絶対パスか、`repvix.yaml`のあるディレクトリからの相対パスを指定する。
- 各リポジトリの`path`は、`base_path`から見た親ディレクトリを表す。
- 末尾のディレクトリ名にはリモートURLから導いたリポジトリ名を使う。

```text
destination = workspace.base_path / repo.path / repository-name
```

```yaml
version: 2
workspace:
  name: example
  base_path: ../sources
repos:
  - name: frontend
    url: git@github.com:acme/frontend.git
    path: apps
    branch: develop
  - name: api
    url: git@github.com:acme/api.git
    path: services
    branch: release/next
```

- 上の例では配置先が`../sources/apps/frontend`と`../sources/services/api`になる。
- 各登録には`name`、`url`、`path`が必要である。
- `name`は`url`から導いたリポジトリ名と一致させる。
- `add`で`--path`を省略すると`path: .`が記録される。
- `path`に絶対パスや`..`を指定すると、`base_path`の外への配置を防ぐためエラーになる。

<a id="prepare-repository-branches"></a>

## ブランチの準備

- `repvix.yaml`の`branch`はリポジトリごとに指定できる任意の項目である。
- `add --branch BRANCH`または`add -b BRANCH`で、準備するブランチを設定に保存する。
- `repvix clone`は未取得のリポジトリを指定ブランチでクローンし、既存のリポジトリも指定ブランチに切り替える。
- 準備するブランチを変更するには、YAMLの`branch`を編集して`repvix clone`を再実行する。
- `branch`がない場合、新規クローンではリモートの既定ブランチを使い、既存のリポジトリでは現在のブランチを保つ。
- `branch`を含まない従来の設定ファイルもそのまま使える。

### 既存リポジトリの切替

- 既存のリポジトリのブランチ切替には、Git 2.23以降の`git switch`を使う。
- 切替時は、ローカル変更の破棄を伴う強制切替やリセットを行わない。
- ローカル変更が競合する場合やブランチが見つからない場合は、該当リポジトリの失敗を表示して残りを処理する。
- 1件でも失敗した場合は、処理終了時に非ゼロの終了コードを返す。
- `clone`は既存のリポジトリでフェッチやプルを行わないため、リモートに新設されたブランチを使う際は事前にフェッチする。
- `repvix branch NAME`と`repvix checkout BRANCH`は全リポジトリの作業ブランチを切り替える一時的な操作であり、YAMLの`branch`は書き換えない。

<a id="import-existing-repositories"></a>

## 既存リポジトリの登録

- 以降の例は前述の設定を使い、ワークスペースのディレクトリから実行する。
- `workspace.base_path`配下のリポジトリは、パスを指定して登録できる。

```sh
repvix import ../sources/apps/frontend
```

- 複数のパスも指定できる。
- 一部で失敗しても残りを処理し、結果の一覧と集計を表示してから非ゼロの終了コードを返す。

```sh
repvix import ../sources/apps/frontend ../sources/services/api
```

- `--regex`は`base_path`配下を再帰的に探索し、`apps/frontend`のような相対パスに正規表現を適用する。
- すべて登録するには`.*`を指定する。

```sh
repvix import --regex '.*'
repvix import --regex '^apps/'
```

- `import`は対象がGit作業ツリーのルートであることを確認し、`origin`のURLから登録に必要な項目を記録する。
- ディレクトリ名は`origin`のURLから導いたリポジトリ名と一致させる。
- `origin`がない場合は、1件だけを対象に`--url`で取得元を指定できる。

```sh
repvix import ../sources/apps/frontend \
  --url git@github.com:acme/frontend.git
```

- 複数パスや正規表現で登録する場合も、リポジトリごとに現在のブランチを記録する。
- 同じリポジトリを再登録すると、設定内のブランチが更新される。
- `--branch`または`-b`で記録するブランチを指定しても、ローカルのブランチは切り替わらない。
- 複数パスや正規表現と組み合わせた`--branch`は、登録対象すべてに適用される。

```sh
repvix import ../sources/apps/frontend --branch release/next
```

- HEADがブランチを指していない状態（detached HEAD）では、後で準備するブランチ名を`--branch`で指定する。
- バージョン1の設定は引き続き読み取れる。
- ローカルパスをURLとして登録済みの配置先を再登録すると、`origin`のURLに置き換えてバージョン2形式で保存する。

<a id="remove-repositories-from-the-configuration"></a>

## リポジトリの登録解除

- `remove`は`repvix.yaml`から登録を取り除き、作業ディレクトリとその中のファイルを保持する。
- 複数の名前や配置先を直接指定するか、`base_path`からの相対配置先を正規表現で指定できる。

```sh
repvix remove api frontend
repvix remove --regex '^apps/'
```

- 直接指定した名前または配置先に不明なものが一つでもあれば、すべての登録を保持する。
- 登録解除後の`sync`は、残ったGit作業ディレクトリを未登録として報告し、処理対象から除く。

<a id="workspace-commands"></a>

## ワークスペースのコマンド

- 次の例は`repvix.yaml`があるディレクトリとその配下で実行できる。

```text
repvix list
repvix status
repvix remove api
repvix branch feature/example
repvix checkout main
repvix sync
repvix sync --rebase
repvix exec -- cargo test
```

- `list`は名前、ワークスペースからの相対配置先、設定ブランチ（未指定は`-`）、リモートを表で表示する。
- `status`はブランチ、上流との差、作業ツリーの状態、変更件数、配置先をリポジトリごとに表示し、最後に全体を集計する。
- 対話端末では変更なし・変更あり・エラーを色で区別し、`NO_COLOR`の設定時やパイプへの出力時は色を付けない。
- `sync`は各リポジトリで`git pull`を実行し、廃止予定の`--rebase`指定時は`git pull --rebase`を使う。
- `branch NAME`は各リポジトリでブランチを作成して切り替える。
- `checkout BRANCH`は各リポジトリで既存のブランチに切り替える。
- `exec`はプログラムを直接起動するため、パイプやリダイレクトを使う場合は`sh -c`などのシェルを明示する。

<a id="stored-commands"></a>

## コマンドの保存と実行

- `repvix command`と`repvix run`は廃止予定である。

```sh
repvix command add test --description "テストを実行する" -- cargo test --all
repvix command list
repvix run test
repvix run test -- --release
repvix command remove test
```

- 保存したコマンドは`repvix.yaml`にプログラム名と引数の配列として格納され、実行時にシェルのコマンド文字列を組み立てる必要がない。

<a id="bash-completion"></a>

## Bashの補完

- 現在のシェルで補完を有効にする。

```sh
source <(repvix completions bash)
```

- ユーザー単位で補完スクリプトをインストールする。

```sh
mkdir -p ~/.local/share/bash-completion/completions
repvix completions bash \
  > ~/.local/share/bash-completion/completions/repvix
```

- 生成されたスクリプトは単独で動作し、`bash-completion`パッケージの補助関数を必要としない。
