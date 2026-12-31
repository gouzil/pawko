import json
import unittest
from authorized_plan import generate

class AuthorizedPlanTest(unittest.TestCase):
    def test_prompt_is_not_fixed_and_failed_revision_never_calls_model(self):
        called=[]
        output={"title":"Trip","total_cents":8200,"members":[{"id":"p","name":"Person","weight":4}],"layout":[{"kind":"total","ref":"","bar":False},{"kind":"member","ref":"p","bar":True}]}
        def fake(messages,schema):
            called.append(messages)
            return {"finish_reason":"stop","content":json.dumps(output)}
        prompt='请设计八十二元的个人旅行记录，显示一个可调整项目'
        plan=generate({"prompt":prompt,"base":None},None,fake)
        self.assertEqual(called[0][-1],{"role":"user","content":prompt})
        self.assertEqual(plan['members'][0]['id'],'p')
        with self.assertRaisesRegex(ValueError,'context missing'):
            generate({"prompt":"更改配色","base":{"build":1,"sha256":"a"*64}},None,fake)
        self.assertEqual(len(called),1)
        revision=generate({"prompt":"更改布局","base":{"build":1,"sha256":"a"*64}},output,fake)
        self.assertEqual(called[-1][-1]['content'],'更改布局')
        self.assertEqual(revision['total_cents'],8200)
        with self.assertRaisesRegex(ValueError,'incomplete'):
            generate({"prompt":prompt,"base":None},None,lambda *_:{"finish_reason":"length","content":json.dumps(output)})

if __name__=='__main__': unittest.main()
