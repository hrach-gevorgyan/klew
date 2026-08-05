/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 26_eg.sas
  Purpose  : Build the SDTM EG domain from the central ECG vendor transfer.
  Inputs   : RAW.ECG, SDTM.DM
  Output   : SDTM.EG
  Author   : Statistical Programming
  Created  : 2023-06-20
  SDTM IG  : 3.4
  ----------------------------------------------------------------------------
  QTcF is calculated by the vendor and transferred; it is not recalculated
  here. Two sources for one number is how two tables come to disagree.
  ----------------------------------------------------------------------------*/

%assert_exists(data=raw.ecg, minobs=1);

proc sort data = raw.ecg out = work.eg_raw;
   by subjid egdtc;
run;

proc transpose data = work.eg_raw out = work.eg_long (rename = (_name_ = egtestcd col1 = egstresn));
   by subjid egdtc visitno;
   var qtcf qtcb qrs pr rr hr;
run;

proc sort data = work.eg_long;
   by subjid egdtc egtestcd;
run;

data work.eg_named;
   set work.eg_long;
   length EGTEST $40 EGSTRESU $10;
   select (upcase(egtestcd));
      when ("QTCF") do; EGTEST = "QTcF Interval"; EGSTRESU = "msec"; end;
      when ("QTCB") do; EGTEST = "QTcB Interval"; EGSTRESU = "msec"; end;
      when ("QRS")  do; EGTEST = "QRS Duration";  EGSTRESU = "msec"; end;
      when ("PR")   do; EGTEST = "PR Interval";   EGSTRESU = "msec"; end;
      when ("RR")   do; EGTEST = "RR Interval";   EGSTRESU = "msec"; end;
      when ("HR")   do; EGTEST = "Heart Rate";    EGSTRESU = "beats/min"; end;
      otherwise     do; EGTEST = "";              EGSTRESU = "";      end;
   end;
   if not missing(egstresn);
run;

proc sort data = work.eg_long;
   by subjid egdtc egtestcd;
run;

data sdtm.eg;
   length STUDYID $8 DOMAIN $2 USUBJID $20 EGTESTCD $8 EGTEST $40
          EGORRES $20 EGSTRESC $20 EGSTRESU $10 EGBLFL $1 EGDTC $19 VISIT $40;

   merge work.eg_named (in = a) sdtm.dm (in = b keep = SUBJID USUBJID);
   by subjid;
   if a;

   STUDYID  = "&studyid";
   DOMAIN   = "EG";
   EGTESTCD = upcase(egtestcd);
   EGSTRESN = egstresn;
   EGSTRESC = strip(put(egstresn, best12.));
   EGORRES  = EGSTRESC;
   EGDTC    = egdtc;
   VISITNUM = visitno;
   VISIT    = put(visitno, avisitnf.);

   keep STUDYID DOMAIN USUBJID EGSEQ EGTESTCD EGTEST EGORRES EGSTRESC
        EGSTRESN EGSTRESU EGBLFL EGDTC VISIT VISITNUM;
run;

proc sort data = sdtm.eg;
   by USUBJID EGTESTCD EGDTC;
run;
