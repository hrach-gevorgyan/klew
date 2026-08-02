%include "macros/mstd_setup.sas";

data sdtm.vs;
   set raw.vitals;

   length studyid $ 20 domain $ 2 usubjid $ 20 vstestcd $ 8 vstest $ 40 vsstresu $ 10;

   studyid = "&studyid";
   domain  = "VS";
   usubjid = catx("-", studyid, siteid, put(subject_number, z4.));

   array _vals{3} systolic diastolic pulse;
   array _cds{3}  $ 8 _temporary_ ("SYSBP", "DIABP", "PULSE");
   array _nms{3}  $ 40 _temporary_ ("Systolic Blood Pressure",
                                    "Diastolic Blood Pressure",
                                    "Pulse Rate");

   do _i = 1 to 3;
      if _vals{_i} ne . then do;
         vstestcd = _cds{_i};
         vstest   = _nms{_i};
         vsstresn = _vals{_i};
         if vstestcd = "PULSE" then vsstresu = "beats/min";
         else vsstresu = "mmHg";
         vsdtc = put(visit_date, yymmdd10.);
         output;
      end;
   end;

   keep studyid domain usubjid visitnum visit vstestcd vstest vsstresn vsstresu vsdtc;
run;

proc sort data=sdtm.vs;
   by usubjid vstestcd visitnum;
run;
