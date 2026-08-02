data x; set adam.adsl; if age>65; run;
proc freq data=x; tables sex*agegr1; run;
data y;
set adam.adae;
if aesev='SEVERE';
run;
proc sql; create table z as select a.*,b.trt01p from y as a left join x as b on a.usubjid=b.usubjid; quit;
proc print data=z; run;
