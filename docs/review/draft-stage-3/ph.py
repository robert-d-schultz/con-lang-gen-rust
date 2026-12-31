import csv,collections as C,unicodedata as U,sys
P={r['ID']:r for r in csv.DictReader(open('phoible/parameters.csv',encoding='utf8'))}
langs=C.defaultdict(dict)  # language -> contribution -> set of names
for r in csv.DictReader(open('phoible/values.csv',encoding='utf8')):
    if r.get('Marginal','').lower()=='true': continue
    inv=r.get('Contribution_ID') or r.get('Inventory_ID')
    langs[r['Language_ID']].setdefault(inv,set()).add(r['Parameter_ID'])
def base(n): return ''.join(c for c in U.normalize('NFD',n) if not U.combining(c) and c not in 'ːˑ̯')
def has(pred): 
    # one inventory per language: the first
    n=t=0
    for l,i in langs.items():
        s=[base(P[p]['Name']) for p in next(iter(i.values()))]
        t+=1; n+=bool(pred(s))
    return n,t,round(100*n/t,1)
def one(cs): return lambda s:any(x in cs for x in s)
fr=set('yøœʏɶ'); bu=set('ɯɤʌ')
print('front rounded',has(one(fr)))
print('back unrounded nonlow ɯɤʌ',has(one(bu)), 'ɯ',has(one({'ɯ'})),'ɤ',has(one({'ɤ'})),'ʌ',has(one({'ʌ'})))
print('dental fric',has(one({'θ','ð'})),'θ',has(one({'θ'})),'ð',has(one({'ð'})))
print('ɸ',has(one({'ɸ'})),'β',has(one({'β'})),'f',has(one({'f'})),'v',has(one({'v'})))
print('ɸ and f',has(lambda s:'ɸ' in s and 'f' in s))
print('none',has(lambda s:'ɸ' not in s and 'f' not in s))
print('β and v',has(lambda s:'β' in s and 'v' in s))
print('x',has(one({'x'})),'ɣ',has(one({'ɣ'})))
print('long C',sum(any('ː' in P[p]['Name'] and P[p].get('SegmentClass','')=='consonant' for p in next(iter(i.values()))) for i in langs.values()))
