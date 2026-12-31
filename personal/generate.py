"""Independent, synthetic-only local-model probe; output is never executed.

This is a diagnostic, not a security gate or a production generator. Even a
passing response must go through dependency, capability and compatibility
checks and the independently verified build sandbox before it can be previewed.
"""
import argparse
import hashlib
import json
import re
import socket
import subprocess
import time
import urllib.request
from pathlib import Path

SYSTEM = ('Generate one original NSH 0.11.1 TSX source file, no markdown. '
          'Use import { mount, signal, Text, View } from "nsh" and '
          'import { Slider } from "nsh/base". A signal is read with x() and '
          'changed with x.set(value). Slider takes value={x()} and '
          'onChange={({ value }) => x.set(value as number)}. End with mount(App). '
          'No network, file access, host calls, other imports, or private data.')
FIRST = ('Create an interactive travel bill page using only synthetic values: '
         'total 300, two adults and one child; start with equal weights. '
         'Provide draggable sliders for weights and display calculated shares. '
         'Return the complete TSX file.')
SECOND = ('Modify the preceding generated TSX to make the child half weight by default '
          'while keeping the existing entered total and weights as state, and retain '
          'the draggable sliders. For 300, zero fixed fee, initial shares should '
          'be 120, 120, 60. Return the complete revised TSX file.')


REPAIR_SYSTEM = ('Create original Native Shell 0.11.1 TSX; use any compatible NSH components '
                 'and layouts. The inputs are synthetic only. No network, file access, host '
                 'calls or external packages. signal values are read with x() and changed with '
                 'x.set(value); Storage.getItem(key) and Storage.setItem(key, text) are async. '
                 'A Slider from nsh/base supports value and onChange receiving {value}. '
                 'Return one complete source file; never hardcode calculated results.')
REPAIR = ('The previous generated page FAILED: it used two sliders for an adult group and '
          'child, displayed percentages instead of three payable amounts, had no editable '
          'total, and its revision overwrote state. Repair it: two adults and one child '
          'must each have independent draggable weights and each show a monetary amount. '
          'Compute amounts from total and all three weights; rounding must preserve the '
          'total. Persist and restore the editable total and three weights so a revised '
          'version keeps user input. Set a child half-weight default only when no saved '
          'data exists; do not overwrite existing inputs. A synthetic total of 300 and '
          'weights [2,2,1] yields [120,120,60]; changing weights must preserve 300. '
          'Include the complete NSH TSX source only.')


FRAGMENT_SYSTEM = ('You write a Native Shell 0.11.1 TSX component, not React or HTML. '
                   'You may use any compatible NSH components. No external packages, '
                   'network, host calls, or private data. Return source code only.')
FRAGMENT = ('The host test page already calculates and persists three editable weights. '
            'Create one real interactive button component for that page. Export a named '
            'function ResetHalf taking props {onReset: () => void}; when pressed it must '
            'call props.onReset exactly once. The host callback sets weights to [2,2,1] '
            'and saves input; do not calculate, hardcode amounts, or replace the callback. '
            'The button must have accessibilityLabel "Reset half shares" and visible '
            'text "Reset half shares". Include all required NSH imports.')


BUSINESS_SYSTEM = ("You create original Native Shell 0.11.1 TSX. The only inputs in this experiment are synthetic. "
                   "Use any compatible NSH components and layout; do not use React, DOM, external services or secrets. "
                   "An existing local module ./split exports split(totalCents: number, weights: number[]): number[]; "
                   "it validates three integer weights, returns three integer-cent shares and preserves their sum. "
                   "NSH exports signal, mount, View, Text and Storage from nsh. A signal is a function x() "
                   "updated with x.set(value). Storage.getItem(key) and Storage.setItem(key, value) return promises. "
                   "nsh/base has Slider with value, min, max, step, accessibilityLabel and onChange receiving {value}; "
                   "Slider needs visible track and thumb styles. Return a complete TSX source file only, no markdown.")
BUSINESS_FIRST = ("Create a travel bill page for two adults and one child using three independent draggable weights, "
                  "editable total and three live monetary amounts and proportional visual bars. Start total 300.00 "
                  "and equal weights, store and restore total and weights under a stable per-app key. Use ./split "
                  "for calculation; do not hardcode result values. Ensure each drag changes only its weight and "
                  "all amounts sum to the current total.")
BUSINESS_SECOND = ("Modify the preceding generated page: a new installation defaults the child to half an adult weight. "
                   "Preserve the same storage key and restore all previously entered total and weights unchanged "
                   "on an upgrade or reopen; only use the new default if nothing was saved. Keep three draggable "
                   "weights, amounts and bars. For 300.00 and weights [2,2,1], the calculated values are "
                   "120.00, 120.00, 60.00; after dragging the sum must remain 300.00. Return the entire revised TSX.")


VIEW_SYSTEM = ("Generate an original Native Shell 0.11.1 TSX UI component, not React or web HTML. "
               "All data are synthetic. Use any compatible NSH components; do not call network, filesystem, "
               "storage, or host APIs. The trusted host owns all calculation and persisted user data. "
               "NSH exports View and Text from nsh, and Slider from nsh/base; Slider value is numeric, "
               "onChange receives {value}, and it needs visible track and thumb styles. "
               "Return a complete TSX module with a default exported component only, no markdown.")
VIEW_FIRST = ("Create the full UI of a travel expense split page as default function BillPage(p). "
              "Its typed props are total: number, weights: number[], amounts: number[], "
              "setWeight: (index: number, value: number) => void, setTotal: (value: number) => void. "
              "Show total, each of two adults and one child with separate draggable weight control, "
              "payable amount in cents divided by 100 and a proportional colored bar. Each drag calls "
              "setWeight with the right index. Offer an editable total. The amounts are supplied by the "
              "existing host and must not be hardcoded. Use visible accessible labels.")
VIEW_SECOND = ("Revise your previous complete component for a child-half rule. All props and their stored "
               "values must remain unchanged on mount or revision. Add a clearly labeled interactive "
               "control that calls a new prop setChildHalf: () => void only when the user activates it. "
               "The trusted host changes and stores the weights and recalculates amounts. Keep all three "
               "drags, amounts, bars and editable total. Return the entire revised module only.")


def classify_business_view(text, finish_reason):
    if finish_reason != "stop": return "incomplete"
    if not text or "<" not in text or "export default" not in text: return "not_tsx"
    if "React.ChangeEvent" in text or "HTMLInputElement" in text or "onValueChange" in text:
        return "incompatible_nsh_api"
    return "manual_semantic_and_isolation_checks_required"


def classify_fragment(text, finish_reason):
    if finish_reason != "stop": return "incomplete"
    if not text or "<" not in text or "ResetHalf" not in text: return "not_tsx"
    return "manual_semantic_and_isolation_checks_required"


INLINE = ("Output one JSX expression to insert into an existing NSH page. The identifiers View, Text and the function resetHalf() are already in scope. The user must be able to press a control labeled Reset half shares and trigger resetHalf once. The host function already updates and saves the three weights. NSH View uses onPress and supports role and accessibilityLabel. Do not import anything or include markdown or a function declaration.")


def classify_inline(text, finish_reason):
    if finish_reason != "stop": return "incomplete"
    if not text or "<" not in text or "resetHalf" not in text: return "not_tsx"
    return "manual_semantic_and_isolation_checks_required"


BUSINESS_FEEDBACK = ("The preceding page failed inspection. Correct ALL of these issues: ./split exports named split, "
                     "not a default export, and expects integer cents plus three integer weights each between 1 and 10. "
                     "Slider is exported from nsh/base, not nsh. NSH signal returns a getter with .set, not a "
                     "destructurable [value,setter] pair. mount is not an effect hook: mount the root component once. "
                     "Storage.getItem is asynchronous; await or use .then before JSON.parse, and do not overwrite saved "
                     "data before restoration completes. Total must be editable, shares must react to each independent "
                     "slider and sum to the current total, and all three bars must follow shares. Preserve the storage "
                     "key and existing stored input while adding the half-child default for new data. Return complete "
                     "valid TSX source only, no markdown.")


def classify_repair(text, finish_reason):
    # There is deliberately no component whitelist or inferred safety decision.
    if finish_reason != "stop": return "incomplete"
    if not text or "<" not in text or "mount(" not in text: return "not_tsx"
    if re.search(r"\b(?:const|let)\s*\[[^]]+\]\s*=\s*signal\s*(?:<[^;()]+>)?\s*\(", text):
        return "invalid_signal_api"
    if re.search(r"\bStorage\.", text) and not re.search(r"import\s*\{[^}]*\bStorage\b[^}]*\}\s*from\s*[\"\']nsh[\"\']", text):
        return "missing_storage_import"
    return "manual_semantic_and_isolation_checks_required"


def classify(text, finish_reason):
    """Reject obviously incomplete output; never treat success as safe to run."""
    if finish_reason != "stop":
        return "incomplete"
    if not text or "<" not in text or "mount(" not in text:
        return "not_tsx"
    # Conservative diagnostic: dynamic component lists need manual review.
    if len(re.findall(r"<Slider\b", text)) < 3 or "onChange" not in text:
        return "missing_three_sliders"
    if not re.search(r"\b(?:const|let)\s+total\s*=\s*signal\s*\(", text):
        return "missing_editable_total"
    if re.search(r'\b(fetch|require|eval)\s*\(|\bimport\s*\(', text):
        return "unsupported_dependency"
    imports = re.findall(r'\bfrom\s*["\']([^"\']+)["\']', text)
    if not imports or any(x not in {"nsh", "nsh/base"} for x in imports):
        return "unsupported_dependency"
    return "needs_independent_checks"


def probe(binary, model, out, repair=None, fragment=False, fragment_repair=None, inline=False, inline_repair=None, business=False, business_repair=None, business_view=False):
    out.mkdir(mode=0o700, parents=True, exist_ok=False)
    sock = socket.socket()
    sock.bind(("127.0.0.1", 0))
    port = sock.getsockname()[1]
    sock.close()
    with (out / "server.log").open("w") as log:
        process = subprocess.Popen([binary, "-m", model, "--host", "127.0.0.1", "--port", str(port),
                                    "-t", "2", "-ngl", "0", "-c", "4096"], stdout=log, stderr=log)
        base = f"http://127.0.0.1:{port}"
        try:
            deadline = time.monotonic() + 60
            while time.monotonic() < deadline:
                if process.poll() is not None:
                    raise RuntimeError("local server exited")
                try:
                    with urllib.request.urlopen(base + "/health", timeout=2) as response:
                        if response.status == 200: break
                except (OSError, urllib.error.URLError):
                    time.sleep(1)
            else:
                raise TimeoutError("local server startup")
            if business_view:
                messages = [{"role": "system", "content": VIEW_SYSTEM}, {"role": "user", "content": VIEW_FIRST}]
            elif business_repair:
                prior = json.loads(Path(business_repair).read_text())
                expected = [{"role": "system", "content": BUSINESS_SYSTEM}, {"role": "user", "content": BUSINESS_FIRST}]
                if len(prior) != 2 or prior[0]["prompt_messages"] != expected or len(prior[1]["output"]) > 30000:
                    raise ValueError("business repair history mismatch")
                expected = expected + [{"role": "assistant", "content": prior[0]["output"]}, {"role": "user", "content": BUSINESS_SECOND}]
                if prior[1]["prompt_messages"] != expected: raise ValueError("business history mismatch")
                messages = [{"role": "system", "content": BUSINESS_SYSTEM},
                            {"role": "user", "content": "Previous failed TSX:\n" + prior[1]["output"] + "\n" + BUSINESS_FEEDBACK}]
            elif business:
                messages = [{"role": "system", "content": BUSINESS_SYSTEM}, {"role": "user", "content": BUSINESS_FIRST}]
            elif inline_repair:
                prior = json.loads(Path(inline_repair).read_text())
                expected = [{"role": "system", "content": FRAGMENT_SYSTEM}, {"role": "user", "content": INLINE}]
                if len(prior) != 1 or prior[0]["prompt_messages"] != expected or len(prior[0]["output"]) > 20000:
                    raise ValueError("inline repair history mismatch")
                messages = expected + [{"role": "assistant", "content": prior[0]["output"]}, {"role": "user", "content": "The official NSH compiler rejected the previous expression because raw text inside View is not displayed. Repair it so the visible label is rendered by a Text element, while preserving the press callback and accessibility. Return only the full JSX expression, no markdown or imports."}]
            elif inline:
                messages = [{"role": "system", "content": FRAGMENT_SYSTEM}, {"role": "user", "content": INLINE}]
            elif fragment_repair:
                prior = json.loads(Path(fragment_repair).read_text())
                expected = [{"role": "system", "content": FRAGMENT_SYSTEM}, {"role": "user", "content": FRAGMENT}]
                if len(prior) != 1 or prior[0]["prompt_messages"] != expected or len(prior[0]["output"]) > 20000:
                    raise ValueError("fragment repair history mismatch")
                messages = expected + [{"role": "assistant", "content": prior[0]["output"]},
                    {"role": "user", "content": "Repair the previous fragment: its nsh/components/button and nsh/hooks/useAccessibilityLabel imports are unavailable in NSH 0.11.1, onClick is not the NSH press event, and a shebang/markdown is not TSX. NSH exports View and Text from nsh; View supports onPress, role and accessibilityLabel. Use supported NSH APIs and return source only; keep the same ResetHalf callback contract."}]
            elif fragment:
                messages = [{"role": "system", "content": FRAGMENT_SYSTEM}, {"role": "user", "content": FRAGMENT}]
            elif repair:
                prior = json.loads(Path(repair).read_text())
                if len(prior) != 2 or prior[0]["prompt_messages"] != [{"role": "system", "content": SYSTEM}, {"role": "user", "content": FIRST}]:
                    raise ValueError("repair input is not this synthetic probe")
                expected = prior[0]["prompt_messages"] + [{"role": "assistant", "content": prior[0]["output"]}, {"role": "user", "content": SECOND}]
                if prior[1]["prompt_messages"] != expected or len(prior[1]["output"]) > 20000:
                    raise ValueError("repair history mismatch")
                messages = [{"role": "system", "content": REPAIR_SYSTEM}, {"role": "user", "content": "Previous failed source:\n" + prior[1]["output"] + "\n" + REPAIR}]
            else:
                messages = [{"role": "system", "content": SYSTEM}, {"role": "user", "content": FIRST}]
            results = []
            for turn in range(1 if repair or fragment or fragment_repair or inline or inline_repair or business_repair else 2):
                if turn:
                    messages.append({"role": "user", "content": VIEW_SECOND if business_view else BUSINESS_SECOND if business else SECOND})
                payload = {"messages": messages, "max_tokens": 1500 if business or business_repair or business_view else 1100 if repair else 700, "temperature": 0,
                           "cache_prompt": False, "chat_template_kwargs": {"enable_thinking": False}}
                encoded = json.dumps(payload, ensure_ascii=False).encode()
                started = time.monotonic()
                request = urllib.request.Request(base + "/v1/chat/completions", data=encoded,
                                                 headers={"Content-Type": "application/json"})
                with urllib.request.urlopen(request, timeout=180) as response:
                    data = json.load(response)
                choice = data["choices"][0]
                text = choice["message"].get("content") or ""
                results.append({"payload_sha256": hashlib.sha256(encoded).hexdigest(),
                                "prompt_messages": json.loads(json.dumps(messages)),
                                "seconds": round(time.monotonic()-started, 2),
                                "finish_reason": choice.get("finish_reason"),
                                "usage": data.get("usage"), "output": text,
                                "classification": (classify_business_view if business_view else classify_repair if business or business_repair else classify_inline if inline or inline_repair else classify_fragment if fragment or fragment_repair else classify_repair if repair else classify)(text, choice.get("finish_reason"))})
                (out / "results.json").write_text(json.dumps(results, ensure_ascii=False, indent=2))
                messages.append({"role": "assistant", "content": text})
            return [r["classification"] for r in results]
        finally:
            process.terminate()
            try: process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", required=True, help="local llama-server executable")
    parser.add_argument("--model", required=True, help="existing local GGUF")
    parser.add_argument("--out", required=True, type=Path, help="new disposable directory")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--repair", help="results.json from the preceding synthetic probe")
    mode.add_argument("--fragment", action="store_true", help="generate an independent interaction fragment")
    mode.add_argument("--fragment-repair", help="results.json from an interaction fragment probe")
    mode.add_argument("--fragment-inline", action="store_true", help="generate an in-scope JSX interaction")
    mode.add_argument("--inline-repair", help="results.json from an inline JSX probe")
    mode.add_argument("--business", action="store_true", help="two-turn synthetic travel-page generation")
    mode.add_argument("--business-repair", help="results.json from the two-turn business probe")
    mode.add_argument("--business-view", action="store_true", help="two-turn generated business UI with host-owned data")
    args = parser.parse_args()
    print(json.dumps(probe(args.server, args.model, args.out, args.repair, args.fragment, args.fragment_repair, args.fragment_inline, args.inline_repair, args.business, args.business_repair, args.business_view)))
