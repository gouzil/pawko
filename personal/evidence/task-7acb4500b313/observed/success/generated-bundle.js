import * as rt from "nsh:rt";
import { append, bindProp, component, element, insert, prop, setup } from "nsh:rt";
import { host, mount, signal } from "nsh";
import { NumberInput, Slider } from "nsh/base";

//#region \0nsh-app
(0, rt.target)?.("0.11.1");
setup(null, null, null, null, "{\"id\":\"com.example.n07.healthy\",\"name\":\"Synthetic N08 model revision\",\"version\":\"1.0.0\",\"build\":2,\"development\":true}");

//#endregion
//#region App.tsx
const plan = {
	"title": "旅行分账",
	"total_cents": 3e4,
	"members": [
		{
			"id": "adult1",
			"name": "成人A",
			"weight": 10
		},
		{
			"id": "adult2",
			"name": "成人B",
			"weight": 10
		},
		{
			"id": "child",
			"name": "儿童",
			"weight": 10
		}
	],
	"layout": [
		{
			"kind": "total",
			"index": 0,
			"bar": false
		},
		{
			"kind": "member",
			"index": 0,
			"bar": true
		},
		{
			"kind": "member",
			"index": 1,
			"bar": true
		},
		{
			"kind": "member",
			"index": 2,
			"bar": true
		}
	]
};
const total = signal(plan.total_cents);
const weights = signal(plan.members.map((m) => m.weight));
const ready = signal(false);
const error = signal("");
const amounts = signal(plan.members.map(() => 0));
const ids = plan.members.map((m) => m.id);
function request() {
	return {
		total: total(),
		ids,
		weights: weights()
	};
}
function validate(result) {
	if (!result || !result.inputs || !Array.isArray(result.amounts) || result.amounts.length !== ids.length) throw new Error("invalid host receipt");
}
function apply(result) {
	validate(result);
	total.set(result.inputs.total);
	weights.set(result.inputs.weights);
	amounts.set(result.amounts);
}
async function open() {
	try {
		const result = await host.call("pawko.split.open", request());
		apply(result);
		confirmed = result;
		ready.set(true);
	} catch {
		error.set("Open denied");
	}
}
let pending = null;
let busy = false;
let confirmed = null;
async function flush() {
	if (busy || !ready()) return;
	busy = true;
	while (pending && ready()) {
		const current = pending;
		pending = null;
		try {
			const result = await host.call("pawko.split.update", current);
			validate(result);
			if (pending) confirmed = result;
			else {
				apply(result);
				confirmed = result;
			}
		} catch {
			pending = null;
			ready.set(false);
			if (confirmed) apply(confirmed);
			error.set("Update denied");
			break;
		}
	}
	busy = false;
}
function update(value) {
	if (!ready()) return;
	total.set(value.total);
	weights.set(value.weights);
	pending = value;
	flush();
}
function updateWeight(i, value) {
	if (!ready() || typeof value !== "number" || !Number.isInteger(value) || value < 1 || value > 10) return;
	const next = weights().slice();
	next[i] = value;
	update({
		total: total(),
		ids,
		weights: next
	});
}
function updateTotal(value) {
	if (!ready() || value === null || !Number.isFinite(value)) return;
	const cents = Math.round(value * 100);
	if (cents < 1 || cents > 1e6) return;
	update({
		total: cents,
		ids,
		weights: weights().slice()
	});
}
open();
function App() {
	return (() => {
		const __nsh_hv0 = element("view");
		prop(__nsh_hv0, "style", {
			padding: 20,
			gap: 8,
			width: 340
		});
		const __nsh_hv1 = element("text");
		insert(__nsh_hv1, () => plan.title);
		const __nsh_hv2 = element("text");
		insert(__nsh_hv2, () => error() || (ready() ? "Ready" : "Loading"));
		const __nsh_hv3 = element("text");
		insert(__nsh_hv3, () => `Total ${(total() / 100).toFixed(2)}`);
		const __nsh_hv4 = element("text");
		insert(__nsh_hv4, () => `${plan.members[0].name} ${(amounts()[0] / 100).toFixed(2)}`);
		const __nsh_hv5 = element("view");
		bindProp(__nsh_hv5, "accessibilityLabel", () => `${plan.members[0].name} graph`);
		bindProp(__nsh_hv5, "style", () => ({
			height: 8,
			width: amounts()[0] / total() * 280,
			backgroundColor: "#208050"
		}));
		const __nsh_hv6 = element("text");
		insert(__nsh_hv6, () => `${plan.members[1].name} ${(amounts()[1] / 100).toFixed(2)}`);
		const __nsh_hv7 = element("view");
		bindProp(__nsh_hv7, "accessibilityLabel", () => `${plan.members[1].name} graph`);
		bindProp(__nsh_hv7, "style", () => ({
			height: 8,
			width: amounts()[1] / total() * 280,
			backgroundColor: "#208050"
		}));
		const __nsh_hv8 = element("text");
		insert(__nsh_hv8, () => `${plan.members[2].name} ${(amounts()[2] / 100).toFixed(2)}`);
		const __nsh_hv9 = element("view");
		bindProp(__nsh_hv9, "accessibilityLabel", () => `${plan.members[2].name} graph`);
		bindProp(__nsh_hv9, "style", () => ({
			height: 8,
			width: amounts()[2] / total() * 280,
			backgroundColor: "#208050"
		}));
		append(__nsh_hv0, __nsh_hv1);
		append(__nsh_hv0, __nsh_hv2);
		append(__nsh_hv0, __nsh_hv3);
		append(__nsh_hv0, __nsh_hv4);
		append(__nsh_hv0, __nsh_hv5);
		append(__nsh_hv0, __nsh_hv6);
		append(__nsh_hv0, __nsh_hv7);
		append(__nsh_hv0, __nsh_hv8);
		append(__nsh_hv0, __nsh_hv9);
		insert(__nsh_hv0, component(Slider, {
			accessibilityLabel: "Equal weights",
			get value() {
				return weights()[0];
			},
			min: 1,
			max: 10,
			step: 1,
			get disabled() {
				return !ready();
			},
			onChange: ({ value }) => {
				if (typeof value === "number" && Number.isInteger(value) && value >= 1 && value <= 10) update({
					total: total(),
					ids,
					weights: weights().map(() => value)
				});
			},
			trackClass: "h-8 justify-center px-[10px]",
			indicatorClass: "h-2 rounded-full",
			thumbStyle: {
				width: 20,
				height: 20,
				backgroundColor: "#777777"
			},
			style: {
				width: 280,
				height: 32
			}
		}), __nsh_hv3);
		insert(__nsh_hv0, component(NumberInput, {
			accessibilityLabel: "Total",
			get value() {
				return total() / 100;
			},
			min: .01,
			max: 1e4,
			step: 1,
			get disabled() {
				return !ready();
			},
			onChange: ({ value }) => updateTotal(value),
			inputStyle: {
				fontSize: 16,
				color: "#111111"
			},
			style: {
				width: 200,
				height: 40
			}
		}), __nsh_hv4);
		insert(__nsh_hv0, component(Slider, {
			get accessibilityLabel() {
				return `${plan.members[0].name} weight`;
			},
			get value() {
				return weights()[0];
			},
			min: 1,
			max: 10,
			step: 1,
			get disabled() {
				return !ready();
			},
			onChange: ({ value }) => updateWeight(0, value),
			trackClass: "h-8 justify-center px-[10px]",
			indicatorClass: "h-2 rounded-full",
			thumbStyle: {
				width: 20,
				height: 20,
				backgroundColor: "#777777"
			},
			style: {
				width: 280,
				height: 32
			}
		}), __nsh_hv5);
		insert(__nsh_hv0, component(Slider, {
			get accessibilityLabel() {
				return `${plan.members[1].name} weight`;
			},
			get value() {
				return weights()[1];
			},
			min: 1,
			max: 10,
			step: 1,
			get disabled() {
				return !ready();
			},
			onChange: ({ value }) => updateWeight(1, value),
			trackClass: "h-8 justify-center px-[10px]",
			indicatorClass: "h-2 rounded-full",
			thumbStyle: {
				width: 20,
				height: 20,
				backgroundColor: "#777777"
			},
			style: {
				width: 280,
				height: 32
			}
		}), __nsh_hv7);
		insert(__nsh_hv0, component(Slider, {
			get accessibilityLabel() {
				return `${plan.members[2].name} weight`;
			},
			get value() {
				return weights()[2];
			},
			min: 1,
			max: 10,
			step: 1,
			get disabled() {
				return !ready();
			},
			onChange: ({ value }) => updateWeight(2, value),
			trackClass: "h-8 justify-center px-[10px]",
			indicatorClass: "h-2 rounded-full",
			thumbStyle: {
				width: 20,
				height: 20,
				backgroundColor: "#777777"
			},
			style: {
				width: 280,
				height: 32
			}
		}), __nsh_hv9);
		return __nsh_hv0;
	})();
}
mount(App);

//#endregion