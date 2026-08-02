%include "macros/mstd_setup.sas";

proc sql;
   create table work.lb_joined as
      select l.*,
             r.low  as lbstnrlo,
             r.high as lbstnrhi,
             u.unit as lbstresu
        from raw.labs         as l
        left join ref.lb_ranges as r
          on upcase(l.test_code) = upcase(r.test_code)
         and l.sex = r.sex
        left join ref.lb_units  as u
          on upcase(l.test_code) = upcase(u.test_code)
       where l.collection_date is not null;
quit;

data sdtm.lb;
   set work.lb_joined;
   length studyid $ 20 domain $ 2 usubjid $ 20 lbtestcd $ 8 lbcat $ 20 lbnrind $ 10;
   studyid  = "&studyid";
   domain   = "LB";
   usubjid  = catx("-", studyid, siteid, put(subject_number, z4.));
   lbtestcd = upcase(test_code);
   lbcat    = upcase(panel);
   lbstresn = result_numeric;
   lbdtc    = put(collection_date, yymmdd10.);

   if lbstresn = . then lbnrind = "";
   else if lbstresn < lbstnrlo then lbnrind = "LOW";
   else if lbstresn > lbstnrhi then lbnrind = "HIGH";
   else lbnrind = "NORMAL";
run;

proc sort data=sdtm.lb;
   by usubjid lbtestcd lbdtc;
run;
