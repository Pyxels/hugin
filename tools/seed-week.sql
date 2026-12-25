-- The week of the training designs, 15 to 21 February 2027, with its season: `just seed-week`, which sets the clock to
-- the Thursday and loads the made-up year first.
DELETE FROM plan_week; DELETE FROM plan_workout; DELETE FROM plan_date; DELETE FROM plan_actual; DELETE FROM plan_refused;
DELETE FROM plan_eased; DELETE FROM plan_adapted; DELETE FROM plan_change; DELETE FROM typical_workout; DELETE FROM typical_week;
DELETE FROM activity_climb; DELETE FROM activity; DELETE FROM training_day;
DELETE FROM setting WHERE key IN('plan_kept','calories_follow_training');

-- The usual week and the easy one.
INSERT INTO typical_week(id,name,is_usual,updated_at) VALUES('0190a','Usual',1,0),('0190b','Easy',0,0);
INSERT INTO typical_workout(id,typical_week,weekday,is_long,kind,is_hard,minutes,distance,climb,note,updated_at) VALUES
('0190a1','0190a',1,0,'rest',0,NULL,NULL,NULL,NULL,0),
('0190a2','0190a',2,0,'run',0,50,8000,50,NULL,0),
('0190a3','0190a',3,0,'run',0,50,8000,50,NULL,0),
('0190a4','0190a',4,0,'run',1,50,8500,200,'6 x 4 min uphill',0),
('0190a5','0190a',5,0,'strength',0,30,NULL,NULL,NULL,0),
('0190a6','0190a',6,1,'run',0,105,15000,250,'Long run',0),
('0190a7','0190a',7,0,'hike',0,40,3000,50,NULL,0),
('0190b1','0190b',1,0,'rest',0,NULL,NULL,NULL,NULL,0),
('0190b2','0190b',2,0,'run',0,40,6500,50,NULL,0),
('0190b4','0190b',4,0,'run',0,45,7000,50,NULL,0),
('0190b5','0190b',5,0,'strength',0,30,NULL,NULL,NULL,0),
('0190b6','0190b',6,1,'run',0,55,8500,100,'Long run',0),
('0190b7','0190b',7,0,'hike',0,40,3000,50,NULL,0);

-- The weeks of the season: their minutes, whether they are easy, and whether they are among the biggest.
CREATE TEMP TABLE season(i INTEGER PRIMARY KEY AUTOINCREMENT,minutes,easy,big);
INSERT INTO season(minutes,easy,big) VALUES
(210,0,0),(240,0,0),(240,0,0),(190,1,0),
(270,0,0),(300,0,0),(330,0,0),(180,1,0),
(330,0,0),(360,0,0),(390,0,1),(240,1,0),
(270,0,0),(240,1,0),(360,0,0),(390,0,0),
(NULL,0,0),(330,0,0),(390,0,0),(450,0,0),(270,1,0),
(420,0,0),(480,0,0),(540,0,1),(300,1,0),
(480,0,0),(540,0,0),(600,0,1),(330,1,0),
(540,0,0),(630,0,0),(720,0,1),(360,1,0),
(480,0,0),(300,1,0),(540,0,0),(170,1,0);
-- The long run gets what the other days leave.
CREATE TEMP TABLE w AS
 SELECT i,date('2027-01-04',((i-1)*7)||' days') monday,minutes,easy,big,minutes-iif(easy,125,190) long FROM season;
INSERT INTO plan_week(id,monday,minutes,climb,longest,phase,note,is_key,is_lighter,created_at,updated_at,typical_week)
 SELECT printf('0190c%02d',i),monday,minutes,iif(i=7,700,minutes*2/50*50),iif(i=7,18000,long*140),
  CASE WHEN i<5 THEN 'Base' WHEN i<18 THEN 'Build' WHEN i<30 THEN 'Mountains' WHEN i<34 THEN 'Peak' ELSE 'Race' END,
  iif(i=7,'Long run Saturday, Sunday easy',NULL),big,easy,0,0,iif(easy,'0190b',NULL)
 FROM w;
INSERT INTO plan_workout(id,day,kind,is_hard,minutes,distance,climb,note,updated_at,typical_workout,filled_day,state)
 SELECT printf('0190d%02d%d',i,weekday),date(monday,(weekday-1)||' days'),kind,is_hard,
  iif(is_long,long,t.minutes),iif(is_long,long*140,distance),iif(is_long,long/10*20,climb),
  note,0,t.id,date(monday,(weekday-1)||' days'),'filled'
 FROM w JOIN typical_workout t ON t.typical_week=iif(easy,'0190b','0190a') WHERE w.minutes>0;
UPDATE plan_workout SET minutes=55,distance=9000,climb=100 WHERE id='0190d072';
UPDATE plan_workout SET minutes=130,distance=18000,climb=300 WHERE id='0190d076';
UPDATE plan_workout SET minutes=45,distance=3500 WHERE id='0190d077';

INSERT INTO plan_date(id,name,first_day,last_day,kind,note,sport,minutes,distance,climb,updated_at) VALUES
('0190e1','Hut weekend','2027-03-13','2027-03-14','no_running','Ski touring, 1,400 m up',NULL,NULL,NULL,NULL,0),
('0190e2','Fox Hill Trail','2027-04-03','2027-04-03','race','Train for it, not to the limit','run',NULL,24000,900,0),
('0190e3','Family in Denmark','2027-04-26','2027-05-02','no_running',NULL,NULL,NULL,NULL,NULL,0),
('0190e4','Two-day mountain test','2027-07-17','2027-07-18','race',NULL,'hike',NULL,40000,2600,0),
('0190e5','Three Lakes Ultra','2027-09-11','2027-09-11','race',NULL,'run',NULL,62000,2400,0);
DELETE FROM plan_workout WHERE EXISTS(SELECT 1 FROM plan_date x WHERE day BETWEEN first_day AND last_day
 AND x.kind IN('race','no_running'));

-- What was done up to the Tuesday, each week a bit more or less than planned.
INSERT INTO activity(id,day,started_local,type,seconds,moving_seconds,metres,climb,kcal,load,zone_1,zone_2,zone_3,zone_4,zone_5)
 SELECT 7000+n,day,day||'T07:00:00',CASE kind WHEN 'run' THEN 'running' WHEN 'hike' THEN 'hiking' ELSE 'strength_training' END,
  minutes*60*k,minutes*60*k,distance*k,climb*k,minutes*11,minutes*(1+is_hard),600,minutes*30,300,iif(is_hard,1200,60),0
 FROM (SELECT rowid n,*,CASE substr(id,6,2) WHEN '01' THEN 0.97 WHEN '02' THEN 1.02 WHEN '03' THEN 0.8 WHEN '04' THEN 0.98
  WHEN '05' THEN 1.02 WHEN '06' THEN 1 ELSE 1.03 END k FROM plan_workout) WHERE day<'2027-02-17' AND kind<>'rest';
UPDATE activity SET seconds=3420,moving_seconds=3420,metres=9200,climb=110,kcal=687 WHERE day='2027-02-16';
UPDATE activity SET seconds=5874,moving_seconds=5874,metres=metres*0.89,climb=climb*0.89 WHERE day='2027-02-13';
INSERT OR REPLACE INTO metric_complete VALUES('activity','2027-01-04','2027-02-18');

-- A green morning.
UPDATE daily_metric SET value=CASE key WHEN 'hrv' THEN 61 WHEN 'sleep_minutes' THEN 444 WHEN 'sleep_score' THEN 82
 WHEN 'resting_heart_rate' THEN 52 ELSE value END WHERE day='2027-02-18';
UPDATE garmin_day SET resting_heart_rate=52 WHERE day='2027-02-18';
UPDATE garmin_sleep SET started_local='2027-02-17T23:21:00',ended_local='2027-02-18T07:00:00',score=82,
 asleep_seconds=444*60,deep_seconds=444*11,light_seconds=444*36,rem_seconds=444*13 WHERE day='2027-02-18';
INSERT INTO checkin(id,day,part,rating,finished,updated_at) VALUES
('0190f1','2027-02-18','morning',4,1,0),('0190f2','2027-02-17','evening',4,1,0);

-- The calorie target of the Monday was kept, so Today asks nothing.
UPDATE target_question SET answer='kept',answered=monday WHERE monday='2027-02-15';
UPDATE expenditure SET is_kept=1 WHERE day='2027-02-15';
