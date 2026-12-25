-- A year of made-up data up to today, for the emulator: `just seed-year`. Needs a new database.
-- The app's today is the day 4 hours ago. What Garmin gave goes by the calendar, so from 0:00 to 4:00 it has the day after too, without its night.
CREATE TEMP TABLE d AS WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<370) SELECT i, date(date('now','localtime','-4 hours'),'-'||i||' days') day FROM n;
INSERT INTO weight_entry(id,day,grams,updated_at,deleted_at) SELECT printf('01900000-0000-7000-8001-%012x',i),day,80000+i*12+abs(random()%600),0,NULL FROM d;
INSERT INTO habit(id,name,icon,created_day,updated_at,counts_earlier) VALUES
('01900000-0000-7000-8002-000000000001','Read','book',date('now','localtime','-4 hours','-366 days'),0,0),
('01900000-0000-7000-8002-000000000002','Stretch','heart',date('now','localtime','-4 hours','-366 days'),0,0),
('01900000-0000-7000-8002-000000000003','Drink water','water',date('now','localtime','-4 hours','-366 days'),0,0),
('01900000-0000-7000-8002-000000000004','Meditate','moon',date('now','localtime','-4 hours','-366 days'),0,0),
('01900000-0000-7000-8002-000000000005','Gym','dumbbell',date('now','localtime','-4 hours','-366 days'),0,0),
('01900000-0000-7000-8002-000000000006','No sweets','cookie',date('now','localtime','-4 hours','-366 days'),0,0),
('01900000-0000-7000-8002-000000000007','Journal','pencil',date('now','localtime','-4 hours','-366 days'),0,0),
('01900000-0000-7000-8002-000000000008','Walk','steps',date('now','localtime','-4 hours','-366 days'),0,0);
INSERT INTO habit_rule(id,habit_id,from_day,kind,target,unit,schedule,schedule_value,archived,updated_at,source)
SELECT replace(id,'8002','8003'),id,date('now','localtime','-4 hours','-366 days'),
 CASE icon WHEN 'water' THEN 'count' WHEN 'moon' THEN 'timed' WHEN 'steps' THEN 'count' ELSE 'yes_no' END,
 CASE icon WHEN 'water' THEN 8 WHEN 'moon' THEN 10 WHEN 'steps' THEN 8000 ELSE 1 END,
 CASE icon WHEN 'water' THEN 'glasses' WHEN 'steps' THEN 'steps' ELSE '' END,
 CASE icon WHEN 'dumbbell' THEN 'times_a_week' ELSE 'daily' END, CASE icon WHEN 'dumbbell' THEN 3 ELSE 0 END,0,0,
 CASE icon WHEN 'steps' THEN 'steps' END FROM habit;
INSERT INTO habit_day(id,habit_id,day,amount,updated_at) SELECT printf('01900000-0000-7000-%04x-%012x',0x8100+row_number() OVER (PARTITION BY d.i),d.i),h.id,d.day,r.target,0
 FROM d JOIN habit h JOIN habit_rule r ON r.habit_id=h.id WHERE h.icon<>'steps' AND (d.i*7+h.rowid*5)%11<9 AND (h.icon<>'dumbbell' OR d.i%2=0) AND d.i<366;
INSERT INTO habit(id,name,icon,created_day,updated_at,position) VALUES
('01900000-0000-7000-8002-000000000009','Late snacks','cookie',date('now','localtime','-4 hours','-366 days'),0,8),
('01900000-0000-7000-8002-00000000000a','Energy drinks','water',date('now','localtime','-4 hours','-366 days'),0,9);
INSERT INTO habit_rule(id,habit_id,from_day,kind,target,unit,schedule,schedule_value,archived,updated_at) VALUES
('01900000-0000-7000-8003-000000000009','01900000-0000-7000-8002-000000000009',date('now','localtime','-4 hours','-366 days'),'avoid_free_days',5,'','daily',0,0,0),
('01900000-0000-7000-8003-00000000000a','01900000-0000-7000-8002-00000000000a',date('now','localtime','-4 hours','-366 days'),'avoid_at_most',3,'','daily',0,0,0);
INSERT INTO habit_day(id,habit_id,day,amount,updated_at) SELECT printf('01900000-0000-7000-8110-%012x',i),'01900000-0000-7000-8002-000000000009',day,1,0 FROM d WHERE i%5=2;
INSERT INTO habit_day(id,habit_id,day,amount,updated_at) SELECT printf('01900000-0000-7000-8111-%012x',i),'01900000-0000-7000-8002-00000000000a',day,1+(i%2),0 FROM d WHERE i%4=1;
-- Meals take turns: `days` are the remainders of the day by 3 that have the food. The lentil stew below fills the lunches left out here.
CREATE TEMP TABLE f(meal,name,kcal,p,c,f,fi,su,sa,g,k,days);
INSERT INTO f VALUES('breakfast','Oats',370,13,59,7,10,1,0.02,80,1,'0 1'),('breakfast','Skyr',63,11,4,0.2,0,4,0.1,250,2,'0 1'),('breakfast','Blueberries',46,0.6,9.5,0.4,3,8,0,125,3,'0 1'),('lunch','Lentil soup',95,6,13,2,4,2,0.9,450,4,'0 2'),('lunch','Rye bread',220,6,43,1.2,8,2,1.2,90,5,'0 2'),('dinner','Pasta',355,12.5,71,1.8,3,3,0.02,120,6,'0'),('dinner','Tomato sauce',52,1.5,7,1.9,1.6,6,0.9,200,7,'0'),('dinner','Parmesan',402,35,0,29,0,0,1.6,30,8,'0'),('snacks','Banana',90,1.1,20,0.3,2.3,17,0,120,9,'0 1 2'),('snacks','Almonds',610,24,6,53,11,5,0.02,30,10,'0 2'),
 ('breakfast','Wholemeal bread',240,9,41,3,7,3,1.1,110,11,'2'),('breakfast','Gouda',356,25,0.1,28,0,0.1,2,40,12,'2'),('breakfast','Egg',137,12.5,0.7,9.3,0,0.7,0.35,60,13,'2'),('dinner','Salmon fillet, fried',208,22,0,13,0,0,0.12,200,14,'1'),('dinner','Potatoes, boiled',76,2,15.6,0.1,1.2,0.8,0.01,300,15,'1'),('dinner','Broccoli',34,3.8,2.7,0.2,3,2.5,0.04,200,16,'1'),('dinner','Rice, cooked',130,2.7,28,0.3,0.4,0.1,0.01,250,17,'2'),('dinner','Chicken breast (fried)',165,31,0,3.6,0,0,0.2,180,18,'2'),('snacks','Apple',52,0.3,11.4,0.4,2,10.3,0,150,19,'1'),('snacks','Quark',67,12,4,0.2,0,4,0.1,250,20,'1');
INSERT INTO own_food(id,name,base,kcal,protein,carbs,fat,fibre,sugar,salt,updated_at,deleted_at,code) SELECT printf('01900000-0000-7000-8004-%012x',k),name,'g',kcal,p,c,f,fi,su,sa,0,NULL,NULL FROM f;
INSERT INTO food_entry(id,day,meal,food,name,base,kcal,protein,carbs,fat,fibre,sugar,salt,quantity,updated_at)
 SELECT printf('01900000-0000-7000-%04x-%012x',0x8200+f.k,d.i),d.day,f.meal,'own:'||printf('01900000-0000-7000-8004-%012x',k),f.name,'g',kcal,p,c,f,fi,su,sa,g+abs(random()%30),0 FROM d JOIN f WHERE instr(f.days,d.i%3) AND (d.i<>3 OR f.k=1) AND d.i<>9;
INSERT INTO food_entry(id,day,meal,food,name,base,kcal,protein,carbs,fat,fibre,sugar,salt,quantity,updated_at)
 SELECT printf('01900000-0000-7000-%04x-%012x',0x8200+f.k,0),date('now','localtime','-4 hours'),f.meal,'own:'||printf('01900000-0000-7000-8004-%012x',k),f.name,'g',kcal,p,c,f,fi,su,sa,g,0 FROM f WHERE k<4;
INSERT INTO recipe(id,name,portions,weight,updated_at,deleted_at) VALUES('01900000-0000-7000-8005-000000000001','Lentil stew',4,1600,0,NULL),('01900000-0000-7000-8005-000000000002','Porridge',2,600,0,NULL);
INSERT INTO recipe_ingredient(owner,position,food,name,base,kcal,protein,carbs,fat,fibre,sugar,salt,quantity,portion_name,portion_size) SELECT '01900000-0000-7000-8005-000000000001',k,'own:'||printf('01900000-0000-7000-8004-%012x',k),name,'g',kcal,p,c,f,fi,su,sa,g*2,NULL,NULL FROM f WHERE k IN(4,5,7,8);
INSERT INTO recipe_ingredient(owner,position,food,name,base,kcal,protein,carbs,fat,fibre,sugar,salt,quantity,portion_name,portion_size) SELECT '01900000-0000-7000-8005-000000000002',k,'own:'||printf('01900000-0000-7000-8004-%012x',k),name,'g',kcal,p,c,f,fi,su,sa,g*2,NULL,NULL FROM f WHERE k<4;
-- The stew for a lunch in three, a portion each, as it was logged.
INSERT INTO food_entry(id,day,meal,food,name,base,kcal,protein,carbs,fat,fibre,sugar,salt,quantity,updated_at,gram)
 SELECT printf('01900000-0000-7000-82ff-%012x',d.i),d.day,'lunch','recipe:01900000-0000-7000-8005-000000000001','Lentil stew','portion',v.*,1,0,0.0025 FROM d
 JOIN (SELECT sum(kcal*g)/200,sum(p*g)/200,sum(c*g)/200,sum(f*g)/200,sum(fi*g)/200,sum(su*g)/200,sum(sa*g)/200 FROM f WHERE k IN(4,5,7,8)) v WHERE d.i%3=1;
INSERT INTO entry_ingredient(owner,position,food,name,base,kcal,protein,carbs,fat,fibre,sugar,salt,quantity)
 SELECT printf('01900000-0000-7000-82ff-%012x',d.i),k,'own:'||printf('01900000-0000-7000-8004-%012x',k),f.name,'g',kcal,p,c,f,fi,su,sa,g/2.0 FROM d JOIN f WHERE d.i%3=1 AND k IN(4,5,7,8);
INSERT INTO food_portion(id,food,base,name,size,updated_at) VALUES('01900000-0000-7000-800c-000000000001','own:01900000-0000-7000-8004-00000000000d','g','piece',60,0),('01900000-0000-7000-800c-000000000002','own:01900000-0000-7000-8004-00000000000b','g','slice',55,0);
-- Nothing is logged 9 days ago, and 11 days ago is left out.
INSERT INTO food_day(id,day,mark,updated_at) SELECT '01900000-0000-7000-800d-000000000001',day,'incomplete',0 FROM d WHERE i=11;
-- A target kept and one accepted, five weeks ago, and the question of this Monday. The numbers of each lead to its target.
CREATE TEMP TABLE m AS SELECT date('now','localtime','-4 hours','weekday 0','-6 days') monday;
INSERT INTO target(id,day,weekly_percent,floor,protein_per_kg,fat_percent,higher_days,higher_percent,expenditure,kg,updated_at,deleted_at) SELECT '01900000-0000-7000-8006-000000000001',date('now','localtime','-4 hours','-366 days'),-0.5,1500,1.8,30,96,15,2650,84,0,NULL
 UNION ALL SELECT '01900000-0000-7000-8006-000000000002',date(monday,'-35 days'),-0.5,1500,1.8,30,96,15,2560,80.7,0,NULL FROM m;
INSERT INTO expenditure(id,day,kcal,origin,kg,is_kept,updated_at,deleted_at) SELECT '01900000-0000-7000-8007-000000000001',date('now','localtime','-4 hours','-366 days'),2650,'typed',NULL,0,0,NULL
 UNION ALL SELECT printf('01900000-0000-7000-8007-%012x',v.column1),date(monday,v.column2||' days'),v.column3,'learned',v.column4,v.column5,0,NULL
 FROM m JOIN (VALUES(2,-56,2590,81,1),(3,-35,2560,80.7,0),(4,0,2470,80.3,0)) v;
INSERT INTO target_question(id,monday,eaten,weekly_kg,goal_kg,counted,days,burned_before,burned,kcal_before,kcal,answer,answered,updated_at)
 SELECT printf('01900000-0000-7000-800e-%012x',v.column1),date(monday,v.column2||' days'),v.column3,v.column4,v.column5,v.column6,28,v.column7,v.column8,v.column9,v.column10,v.column11,iif(v.column11 IS NULL,NULL,date(monday,v.column2||' days')),0
 FROM m JOIN (VALUES(1,-56,2491,-0.09,-0.4,28,2650,2590,2190,2140,'kept'),(2,-35,2450,-0.1,-0.4,28,2650,2560,2190,2120,'accepted'),(3,0,2375,-0.08,-0.4,26,2560,2470,2120,2030,NULL)) v;
INSERT INTO checkin(id,day,part,rating,finished,updated_at) SELECT printf('01900000-0000-7000-%04x-%012x',0x8300+p.column1,i),day,p.column2,1+abs(random()%5),1,0 FROM d JOIN (VALUES(1,'morning'),(2,'evening')) p WHERE i>1;
INSERT INTO daily_metric(day,key,value) SELECT day,v.column1,v.column2+abs(random()%v.column3) FROM (SELECT day FROM d UNION SELECT date('now','localtime','-4 hours') UNION SELECT date('now','localtime')) JOIN (VALUES('steps',5000,7000),('floors',3,12),('sleep_minutes',390,110),('sleep_score',65,30),('intensity_minutes',0,60),('resting_heart_rate',50,8),('hrv',45,20),('stress',20,20),('body_battery',60,40),('active_kcal',300,500),('total_kcal',2300,500)) v
 WHERE day<=date('now','localtime','-4 hours') OR v.column1 NOT IN('sleep_minutes','sleep_score','hrv');
-- A red morning, once its check-in is done: short sleep and a low HRV.
INSERT INTO daily_metric(day,key,value) SELECT day,'hrv_low',44 FROM daily_metric WHERE key='hrv';
UPDATE daily_metric SET value=CASE key WHEN 'hrv' THEN 36 ELSE 318 END WHERE day=date('now','localtime','-4 hours') AND key IN('hrv','sleep_minutes');
CREATE TEMP TABLE w AS WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i+1 FROM n WHERE i<29) SELECT i, date('now','localtime','-4 hours','weekday 0',(i*7-76)||' days') monday, CASE WHEN i=6 THEN 230 ELSE 185+i%3*10 END minutes FROM n;
INSERT INTO plan_week(id,monday,minutes,climb,longest,phase,note,is_key,is_lighter,created_at,updated_at,deleted_at) SELECT printf('01900000-0000-7000-8008-%012x',i),monday,minutes,300+i*20,12000+i*400,CASE WHEN i<12 THEN 'Base' WHEN i<26 THEN 'Build' ELSE 'Taper' END,CASE i%5 WHEN 0 THEN 'Keep the easy runs easy' END,i%8=6,i%4=3,0,0,NULL FROM w;
INSERT INTO plan_workout(id,day,kind,is_hard,minutes,distance,climb,note,updated_at,deleted_at) SELECT printf('01900000-0000-7000-%04x-%012x',0x8400+v.column1,i),date(monday,v.column1||' days'),v.column2,v.column3,v.column4,v.column5,v.column6,v.column7,0,NULL
 FROM w JOIN (VALUES(0,'rest',0,NULL,NULL,NULL,NULL),(1,'run',0,50,8000,60,NULL),(3,'run',1,45,7500,250,'6 x 4 min uphill'),(4,'strength',0,30,NULL,NULL,NULL),(5,'run',0,100,15000,200,'Long run'),(6,'bike',0,75,NULL,NULL,NULL)) v WHERE i<11 AND NOT(i=6 AND v.column1=5);
INSERT INTO typical_week(id,name,is_usual,updated_at) VALUES('01900000-0000-7000-800b-000000000001','Build',1,0),('01900000-0000-7000-800b-000000000002','Easy',0,0);
INSERT INTO typical_workout(id,typical_week,weekday,is_long,kind,is_hard,minutes,distance,climb,note,updated_at)
 SELECT printf('01900000-0000-7000-%04x-%012x',0x8500+v.column1,v.column2),printf('01900000-0000-7000-800b-%012x',v.column1),v.column2,v.column3,v.column4,v.column5,v.column6,v.column7,v.column8,v.column9,0
 FROM (VALUES(1,1,0,'rest',0,NULL,NULL,NULL,NULL),(1,2,0,'run',0,50,8000,50,NULL),(1,4,0,'run',1,45,7500,250,'6 x 4 min uphill'),(1,5,0,'strength',0,30,NULL,NULL,NULL),(1,6,1,'run',0,100,15000,200,'Long run'),(1,7,0,'bike',0,75,NULL,NULL,NULL),
 (2,2,0,'run',0,40,6500,50,NULL),(2,4,0,'run',0,40,6500,50,NULL),(2,6,1,'hike',0,90,7000,200,NULL)) v;
-- This week goes by today: an easy run two days ago, one yesterday, which is missed below, a hard one today, and easy ones to come. A Monday misses nothing, and a Sunday has nothing to come.
INSERT INTO typical_week(id,name,updated_at) VALUES('01900000-0000-7000-800b-000000000003','Even',0);
INSERT INTO typical_workout(id,typical_week,weekday,is_long,kind,is_hard,minutes,distance,climb,note,updated_at)
 SELECT printf('01900000-0000-7000-8503-%012x',wd),'01900000-0000-7000-800b-000000000003',wd,0,v.column2,v.column3,v.column4,v.column5,v.column6,v.column7,0
 FROM (SELECT v.*,(strftime('%w','now','localtime','-4 hours')+6)%7+1+v.column1 wd FROM (VALUES(-3,'bike',0,60,NULL,NULL,NULL),(-2,'run',0,40,6500,50,NULL),(-1,'run',0,40,6500,50,NULL),(0,'run',1,45,7500,250,'6 x 4 min uphill'),(1,'run',0,50,8000,60,NULL),(2,'strength',0,30,NULL,NULL,NULL),(3,'hike',0,90,7000,200,NULL)) v) v WHERE wd BETWEEN 1 AND 7;
UPDATE plan_week SET typical_week='01900000-0000-7000-800b-000000000003',(minutes,climb,longest)=(SELECT sum(minutes),sum(climb),max(distance) FROM typical_workout WHERE typical_week='01900000-0000-7000-800b-000000000003' AND kind IN('run','hike')) WHERE monday=(SELECT monday FROM w WHERE i=10);
-- The weeks to come as the core fills them: from the usual week with a longer and longer long run, or from the easy one. Week 15 has no workouts and week 20 no goal.
UPDATE plan_week SET is_unfilled=1 WHERE monday IN(SELECT monday FROM w WHERE i<10 OR i=15);
CREATE TEMP TABLE l AS SELECT i,monday,15000+(i-11)*400 metres FROM w WHERE i>10 AND i%4<>3 AND i<>20;
ALTER TABLE l ADD COLUMN minutes; ALTER TABLE l ADD COLUMN climb;
UPDATE l SET minutes=CAST(round(metres/750.0) AS INTEGER)*5,climb=CAST(round(metres/3750.0) AS INTEGER)*50;
UPDATE plan_week SET (minutes,climb,longest)=(SELECT 95+l.minutes,300+l.climb,metres FROM l WHERE l.monday=plan_week.monday) WHERE monday IN(SELECT monday FROM l);
UPDATE plan_week SET typical_week='01900000-0000-7000-800b-000000000002',minutes=170,climb=300,longest=7000 WHERE monday IN(SELECT monday FROM w WHERE i>10 AND i%4=3 AND i<>15);
UPDATE plan_week SET minutes=225,climb=340 WHERE monday=(SELECT monday FROM w WHERE i=11);
UPDATE plan_week SET minutes=NULL,climb=NULL,longest=NULL WHERE monday=(SELECT monday FROM w WHERE i=20);
DELETE FROM plan_workout WHERE day BETWEEN (SELECT monday FROM w WHERE i=10) AND (SELECT date(monday,'6 days') FROM w WHERE i=10);
INSERT INTO plan_workout(id,day,kind,is_hard,minutes,distance,climb,note,updated_at,typical_workout,filled_day,state)
 SELECT printf('01900000-0000-7000-%04x-%012x',0x8600+t.weekday,w.i),date(p.monday,(t.weekday-1)||' days'),t.kind,t.is_hard,iif(t.is_long,coalesce(l.minutes,t.minutes),t.minutes),iif(t.is_long,coalesce(l.metres,t.distance),t.distance),iif(t.is_long,coalesce(l.climb,t.climb),t.climb),t.note,0,t.id,date(p.monday,(t.weekday-1)||' days'),'filled'
 FROM plan_week p JOIN w ON w.monday=p.monday LEFT JOIN l ON l.i=w.i JOIN typical_workout t ON t.typical_week=coalesce(p.typical_week,'01900000-0000-7000-800b-000000000001') WHERE w.i>=10 AND p.is_unfilled=0 AND p.minutes>0;
-- One of them the user made shorter, which stays.
UPDATE plan_workout SET minutes=30,distance=5000,state='own' WHERE id=printf('01900000-0000-7000-%04x-%012x',0x8602,12);
-- A long ride tomorrow, on a Sunday today, makes this week harder than usual: Food suggests more calories.
INSERT INTO plan_workout(id,day,kind,is_hard,minutes,distance,climb,note,updated_at) SELECT '01900000-0000-7000-8700-000000000001',min(date('now','localtime','-4 hours','+1 day'),date(monday,'6 days')),'bike',0,300,NULL,NULL,'Ride around the lake',0 FROM w WHERE i=10;
-- A race of last month, one soon and a far one, and time off across two weeks, which clears what is filled in on its days.
INSERT INTO plan_date(id,name,first_day,last_day,kind,note,sport,minutes,distance,climb,updated_at) SELECT printf('01900000-0000-7000-800a-%012x',i),v.column2,date(monday,v.column3||' days'),date(monday,v.column4||' days'),v.column5,v.column6,v.column7,v.column8,v.column9,v.column10,0
 FROM w JOIN (VALUES(6,'Hill Race',5,5,'race',NULL,'run',75,12000,400),(11,'Town Run',6,6,'race',NULL,'run',55,10000,40),(13,'Holiday by the sea',2,9,'no_running','No running shoes',NULL,NULL,NULL,NULL),(20,'Club evening',3,3,'note',NULL,NULL,NULL,NULL,NULL),(28,'Lake Trail',5,5,'race','Start at 9:00','run',NULL,42000,900)) v ON v.column1=i;
DELETE FROM plan_workout WHERE state='filled' AND EXISTS(SELECT 1 FROM plan_date x WHERE x.kind IN('race','no_running') AND plan_workout.day BETWEEN x.first_day AND x.last_day);
-- What was done of it, nearly as planned. Last week: Tuesday shorter, an extra walk on Wednesday, Thursday on a treadmill without climbing, no strength on Friday, Saturday faster.
CREATE TEMP TABLE a AS SELECT 9000000000+p.rowid id,p.day,p.kind,w.i,strftime('%w',p.day) wd,p.minutes*60.0*(95+p.rowid%11)/100 s,p.distance*(97+p.rowid%7)/100.0 m,p.climb*1.05 c
 FROM (SELECT rowid,day,kind,minutes,distance,climb,deleted_at FROM plan_workout UNION ALL SELECT 5000+rowid,first_day,sport,minutes,distance,climb,deleted_at FROM plan_date WHERE kind='race') p JOIN w ON p.day BETWEEN w.monday AND date(w.monday,'6 days') WHERE p.deleted_at IS NULL AND p.kind<>'rest' AND p.day<date('now','localtime','-4 hours');
DELETE FROM a WHERE i=9 AND wd='5';
DELETE FROM a WHERE i=10 AND day=date('now','localtime','-4 hours','-1 day');
UPDATE a SET s=1200,m=3300,c=25 WHERE i=9 AND wd='2';
UPDATE a SET kind='treadmill',c=NULL WHERE i=9 AND wd='4';
INSERT INTO a SELECT 9000009999,date(monday,'2 days'),'walk',i,'3',2700,3600,20 FROM w WHERE i=9;
INSERT INTO activity(id,day,started_local,type,seconds,moving_seconds,metres,climb,kcal,load,zone_1,zone_2,zone_3,zone_4,zone_5)
 SELECT id,day,day||'T18:00:00',CASE kind WHEN 'run' THEN 'running' WHEN 'hike' THEN 'hiking' WHEN 'walk' THEN 'walking' WHEN 'treadmill' THEN 'treadmill_running' WHEN 'bike' THEN 'road_biking' ELSE 'strength_training' END,
  s*1.05,s,m,c,s/6,s/40,s*0.25,s*(CASE WHEN i=9 AND wd='6' THEN 0.15 ELSE 0.6 END),s*(CASE WHEN i=9 AND wd='6' THEN 0.35 ELSE 0.1 END),s*(CASE WHEN i=9 AND wd='6' THEN 0.25 ELSE 0.05 END),0 FROM a;
INSERT INTO metric_complete(key,from_day,until_day) SELECT 'activity',min(monday),date('now','localtime') FROM w;
INSERT INTO metric_complete(key,from_day,until_day) SELECT 'steps',min(day),date('now','localtime') FROM d;
-- What Garmin gave, as Health shows it: a year of nights, days until now, and activities since before the plan. The watch was off for two nights last week.
INSERT INTO daily_metric(day,key,value) SELECT day,'hrv_high',66 FROM daily_metric WHERE key='hrv_low';
INSERT INTO daily_metric(day,key,value) SELECT day,'body_battery_highest',min(value+abs(random()%8),100) FROM daily_metric WHERE key='body_battery';
DELETE FROM daily_metric WHERE key IN('sleep_minutes','sleep_score','hrv','hrv_low','hrv_high') AND day IN(date('now','localtime','-9 days'),date('now','localtime','-10 days'));
INSERT INTO garmin_sleep(day,started_local,ended_local,asleep_seconds,nap_seconds,deep_seconds,light_seconds,rem_seconds,awake_seconds,score,need_minutes,raw)
 SELECT day,strftime('%Y-%m-%dT%H:%M:%S',day||'T07:00:00',(late-m-15)||' minutes'),strftime('%Y-%m-%dT%H:%M:%S',day||'T07:00:00',late||' minutes'),m*60,iif(late%9=0,1500,0),m*11,m*36,m*13,900,score,450+late%4*10,'{}'
 FROM (SELECT s.day,CAST(s.value AS INTEGER) m,abs(random()%50) late,(SELECT CAST(value AS INTEGER) FROM daily_metric x WHERE x.key='sleep_score' AND x.day=s.day) score FROM daily_metric s WHERE s.key='sleep_minutes');
INSERT INTO garmin_day(day,steps,steps_goal,floors,resting_heart_rate,stress,body_battery,active_kcal,total_kcal,raw)
 SELECT s.day,s.value,8000,(SELECT CAST(value AS INTEGER) FROM daily_metric x WHERE x.key='floors' AND x.day=s.day),(SELECT CAST(value AS INTEGER) FROM daily_metric x WHERE x.key='resting_heart_rate' AND x.day=s.day),(SELECT CAST(value AS INTEGER) FROM daily_metric x WHERE x.key='stress' AND x.day=s.day),(SELECT CAST(value AS INTEGER) FROM daily_metric x WHERE x.key='body_battery' AND x.day=s.day),(SELECT CAST(value AS INTEGER) FROM daily_metric x WHERE x.key='active_kcal' AND x.day=s.day),(SELECT CAST(value AS INTEGER) FROM daily_metric x WHERE x.key='total_kcal' AND x.day=s.day),
  json_object('wellnessChronology',json_object('endTimestampLocal',iif(s.day=date('now','localtime'),strftime('%Y-%m-%dT%H:%M:%S','now','localtime'),date(s.day,'+1 day')||'T00:00:00'))) FROM (SELECT day,CAST(value AS INTEGER) value FROM daily_metric WHERE key='steps') s;
INSERT INTO activity(id,day,started_local,type,seconds,moving_seconds,metres,climb,kcal,load,zone_1,zone_2,zone_3,zone_4,zone_5)
 SELECT 8000000000+i,day,day||'T18:00:00',iif(wd='4','trail_running','running'),m*60,m*60,m*160,m*2,m*11,m*iif(wd='4',2.4,1.4),m*12,m*iif(wd='4',12,40),m*8,m*iif(wd='4',28,0),0
 FROM (SELECT i,day,strftime('%w',day) wd,CASE strftime('%w',day) WHEN '6' THEN 95 ELSE 50 END m FROM d) WHERE wd IN('2','4','6') AND day<(SELECT min(monday) FROM w);
UPDATE metric_complete SET from_day=(SELECT min(day) FROM d) WHERE key='activity';
INSERT INTO garmin_activity(id,day,started_local,type,name,seconds,metres,kcal,raw) SELECT id,day,started_local,type,'Made up',seconds,metres,kcal,json_object('averageHR',140+id%25,'maxHR',165+id%20) FROM activity;
INSERT INTO garmin_kind(kind,synced_day,reached) SELECT column1,date('now','localtime'),'2005-01-01' FROM (VALUES('daily'),('sleep'),('hrv'),('activities'));
UPDATE garmin_sync SET synced_at=strftime('%s','now')*1000; -- just now and with all of the past, so none starts by itself
INSERT INTO checkin_chosen_tag(id,checkin_id,tag_id,updated_at) SELECT printf('01900000-0000-7000-8900-%012x',row_number() OVER ()),c.id,t.id,0
 FROM checkin c JOIN checkin_tag t ON (c.rowid*7+t.rowid*11)%37=0 WHERE c.part='evening';
