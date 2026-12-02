# 開発ガイド

- repvixの導入と基本操作は[README](README.md)に記載している。
- マニフェストの形式とフィールドの制約は[データ構造の仕様](docs/S001_data_structure.md)を参照する。

<a id="development"></a>

## 開発時のチェック

- 開発にはRust 1.85以降、Git、Python 3が必要である。
- 以下のチェックをリポジトリのルートで実行する。

```sh
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all
python3 -m unittest discover -s tests -p 'test_install.py' -v
```

<a id="publishing-a-release"></a>

## リリースの公開

- GitHub Actionsの`Build and release`は、プルリクエストと`main`へのプッシュでテストと4プラットフォーム分のパッケージ作成を行う。
- `v*`タグをプッシュすると、`install.sh`、プラットフォームごとの`repvix-<target>.tar.gz`、各アーカイブに対応する`.sha256`ファイルを含むGitHubリリースが作成される。
- ワークフローはすべての配布ファイルをドラフトにアップロードしてから公開する。
- プレリリース接尾辞のあるタグはプレリリースとして公開され、インストーラーの`--version`で指定できる。

1. `Cargo.toml`のパッケージバージョンを公開する値（例は`1.2.0`）に更新する。
2. `cargo check`を実行して`Cargo.lock`を更新する。
3. 更新したファイルをインストーラーとワークフローとともにコミットする。
4. 次の例のようにコミットと対応するタグをプッシュする。

```sh
git push origin main
git tag -a v1.2.0 -m "Release v1.2.0"
git push origin v1.2.0
```

- タグ名は`Cargo.toml`のパッケージバージョンの先頭に`v`を付けた値と完全に一致させる。
- curlを使ったインストールはワークフローの完了後に実行する。
- 公開済みリリースの変更を配布する場合は、新しいバージョンを使う。
