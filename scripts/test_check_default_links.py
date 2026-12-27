import unittest

from check_default_links import check_coop_features, package_features, parse_tree, violations


LINUX = "x86_64-unknown-linux-gnu"
DEFAULT_TREE = """0turnstone v0.1.0 (/checkout) [default]
1mod-host v1.0 []
2wasmtime v51.0 []
1graphshell-host v1.0 [coop,native,webrtc-join]
2mere-transport v1.0 []
3iroh v1.0 []
"""
COOP_TREE = """0graphshell-host v1.0
1graphshell-host feature "native"
2graphshell-host feature "custody-client"
3graphshell-host feature "coop"
4turnstone v0.1.0 (/checkout)
5turnstone feature "default" (command-line)
1graphshell-host feature "webrtc-join"
2graphshell-host feature "native" (*)
"""


def check(extra="", features="default", source=DEFAULT_TREE, target=LINUX):
    tree = parse_tree(source.replace("[default]", f"[{features}]") + extra)
    return violations(tree, package_features(tree[1]), target)


class CompositionTests(unittest.TestCase):
    def test_default_mods_and_invited_graphs(self):
        self.assertEqual(check(), [])
        self.assertEqual(check_coop_features(parse_tree(COOP_TREE), {"default"}), [])

    def test_cargo_abbreviations_preserve_an_unrelated_path_to_a_shared_subtree(self):
        extra = "1other v1.0 []\n2mod-host v1.0 [] (*)\n2mere-transport v1.0 [] (*)\n"
        problems = check(extra)
        for path in ["other -> mod-host -> wasmtime", "other -> mere-transport -> iroh"]:
            self.assertTrue(any(path in problem for problem in problems), problems)

    def test_distinct_versions_have_distinct_descendants(self):
        extra = ("1document-host v1.0 []\n2wasmtime-wasi v51.0 (git#abc) []\n3wasmtime v51.0 [] (*)\n"
                 "1other v1.0 []\n2wasmtime-wasi v51.0 (git#def) []\n")
        self.assertEqual(check(extra), [])

    def test_an_unrelated_path_inside_an_admitted_host_is_reported(self):
        for host, package in [("graphshell-host v1.0 [coop,native,webrtc-join]", "iroh"),
                              ("mod-host v1.0 []", "wasmtime")]:
            extra = f"1{host}\n2unrelated v1.0 []\n3{package} v1.0 []\n"
            self.assertTrue(any(f"unrelated -> {package}" in failure for failure in check(extra)))

    def test_default_requires_both_features_to_stay_wired(self):
        self.assertTrue(check(source=DEFAULT_TREE.replace("2wasmtime v51.0 []\n", "")))
        self.assertTrue(check(source=DEFAULT_TREE.replace("coop,native", "native")))
        self.assertTrue(check(source=DEFAULT_TREE.replace("2mere-transport", "2some-transport")))

    def test_desktop_mod_exception_is_target_specific(self):
        self.assertTrue(check(target="wasm32-unknown-unknown"))
        source = DEFAULT_TREE.replace("1mod-host v1.0 []\n2wasmtime v51.0 []\n", "")
        self.assertEqual(check(source=source, target="wasm32-unknown-unknown"), [])

    def test_direct_or_transitive_peer_feature_bypass_is_detected(self):
        for origin in ['3turnstone v0.1.0 (/checkout) (*)',
                       '3other v1.0\n4turnstone v0.1.0 (/checkout) (*)']:
            tree = parse_tree(COOP_TREE + '2graphshell-host feature "custody-client"\n' + origin)
            self.assertTrue(check_coop_features(tree, {"default"}))

    def test_explicit_native_request_is_scoped_to_its_turnstone_feature(self):
        rows = COOP_TREE + '1graphshell-host feature "native"\n2turnstone feature "peers"\n'
        self.assertEqual(check_coop_features(parse_tree(rows), {"peers"}), [])
        rows += '2turnstone feature "unrelated" (command-line)\n'
        self.assertTrue(check_coop_features(parse_tree(rows), {"peers", "unrelated"}))

    def test_optional_implementations_still_require_a_selection(self):
        for package in ["firewheel", "hocket-app", "hocket-host", "hocket-engine", "audio-runtime", "knot-editor", "distillery", "servo", "welding",
                        "scrying", "retinue", "app-host", "wasmtime", "mere-transport"]:
            with self.subTest(package=package):
                self.assertTrue(check(f"1{package} v1.0 []\n"))
        self.assertTrue(check("1mere-athanor v1.0 [workshop-worker,workshop-native]\n"))
        self.assertTrue(check(source=DEFAULT_TREE.replace("webrtc-join]", "webrtc-join,webrtc-session]")))
        self.assertFalse(check("1grafting v1.0 []\n"))

    def test_selected_host_must_reach_its_supplier(self):
        self.assertTrue(check(features="audio"))
        only_player = "1redshank-playback v1.0 [native]\n2firewheel v1.0 []\n"
        self.assertIn("audio must admit hocket-engine", check(only_player, features="audio"))
        self.assertTrue(check(features="workshop", extra="1mere-athanor v1.0 []\n"))
        self.assertTrue(check(features="wasm"))
        self.assertEqual(check("1app-host v1.0 []\n2wasmtime v51.0 [] (*)\n"
                               "1wasmtime v51.0 [] (*)\n", features="wasm"), [])

    def test_enabled_peer_service_and_unrelated_peer_dependency(self):
        extra = ("1knot-editor v1.0 []\n2iroh v1.0 [] (*)\n1mere-transport v1.0 [] (*)\n"
                 "1redshank-playback v1.0 [native]\n2firewheel v1.0 []\n"
                 "1hocket-app v0.1 []\n1hocket-engine v0.1 []\n1hocket-host v0.1 []\n1audio-runtime v0.1 []\n"
                 "1mere-athanor v1.0 [workshop-native,workshop-worker]\n")
        selected = "audio,authoring,peers,workshop"
        self.assertEqual(check(extra, selected), [])
        self.assertTrue(check(extra + "1other v1.0 []\n2iroh v1.0 [] (*)\n", selected))
        self.assertTrue(check(extra.replace("1mere-transport v1.0 [] (*)\n", ""), selected))

    def test_media_player_only_with_audio_or_servo(self):
        self.assertTrue(check("1servo-media-player v1.0 []\n"))
        self.assertEqual(check("1servo v1.0 []\n1graft-engine v1.0 []\n"
                               "1servo-media-player v1.0 []\n", features="servo"), [])

    def test_malformed_or_wrong_root_is_not_a_pass(self):
        for text in ("", "bad row", "0turnstone v0.1 []\n2bad v1.0 []", "0other v1.0 []"):
            with self.assertRaises(ValueError):
                check(source=text)
