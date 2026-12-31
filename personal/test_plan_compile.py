import json
import unittest
from plan_probe import validate, validate_id, check_short, check_travel
from plan_compile import compile_plan


def sample(count):
    return {"title":"Synthetic", "total_cents":24000,
            "members":[{"id":f"p{i}","name":f"Person {i}","weight":1} for i in range(count)],
            "layout":[{"kind":"total","index":0,"bar":False}] +
                     [{"kind":"member","index":i,"bar":True} for i in range(count)]}


class PlanCompilerTest(unittest.TestCase):
    def test_not_fixed_to_three_and_rejects_unbound_nodes(self):
        for n in (2,4):
            source=compile_plan(sample(n))
            self.assertEqual(source.count('<Slider '),n)
            self.assertEqual(source.count(' graph`'),n)
        bad=sample(2);bad["layout"][-1]["index"]=2
        with self.assertRaises(ValueError):compile_plan(bad)

    def test_semantics_are_checked_separately(self):
        p=sample(4)
        for person,name in zip(p["members"],["Ada","Bo","Cy","Dee"]): person["name"]=name
        check_short(p)
        p["members"][2]["weight"]=2
        with self.assertRaisesRegex(ValueError,"equal shares"): check_short(p)

    def test_travel_semantics_fail_closed(self):
        p=sample(3);p["total_cents"]=30000
        p["members"][2]["name"]="Child"
        check_travel(p)
        with self.assertRaisesRegex(ValueError,"half"): check_travel(p, True)
        p["members"][0]["weight"]=2;p["members"][1]["weight"]=2
        check_travel(p, True)
        p["members"][2]["name"]="儿童"
        check_travel(p, True)
        p["members"][2]["name"]="Unidentified"
        with self.assertRaisesRegex(ValueError,"identify"): check_travel(p, True)

    def test_id_binding_and_literal_escaping(self):
        plan=sample(2)
        plan["layout"]=[{"kind":"member","ref":"p1","bar":True},
                        {"kind":"total","ref":"","bar":False},
                        {"kind":"member","ref":"p0","bar":False}]
        normalized=validate_id(plan)
        self.assertEqual([n["index"] for n in normalized["layout"]],[1,0,0])
        plan["members"][0]["name"]='x";evil()//'
        source=compile_plan(validate_id(plan))
        self.assertIn('x\\";evil()//',source)
        plan["layout"][0]["ref"]="unknown"
        with self.assertRaises(ValueError):validate_id(plan)


if __name__=="__main__":unittest.main()

class HostPlanTest(unittest.TestCase):
    def test_host_controls_money_and_storage(self):
        from plan_host_compile import compile_host_plan
        source = compile_host_plan(sample(3))
        self.assertIn('host.call("pawko.split.open"', source)
        self.assertIn('host.call("pawko.split.update"', source)
        self.assertNotIn('Storage.', source)
        self.assertNotIn('split(total()', source)

    def test_travel_controls_keep_plan_data_and_require_explicit_apply(self):
        from plan_host_compile import compile_host_plan

        plan = sample(3)
        plan["title"] = '  <Text>{`Total'
        source = compile_host_plan(plan, travel=True, revision=True)
        payload = next(line for line in source.splitlines() if line.startswith("const plan = "))
        self.assertEqual(json.loads(payload.removeprefix("const plan = ").removesuffix(";")), plan)
        self.assertIn('accessibilityLabel="车费"', source)
        self.assertIn('onPress={()=>update({...request(),weights:plan.members.map(m=>m.weight)})}', source)
        self.assertNotIn('应用新版分账比例', compile_host_plan(plan, travel=True))
