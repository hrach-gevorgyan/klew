%include "macros/mstd_setup.sas";
%include "macros/m_export_rtf.sas";

proc format;
   value $sexf "M" = "Male" "F" = "Female" other = "Unknown";
run;

proc freq data=adam.adsl noprint;
   where saffl = "Y";
   tables trt01p * sex     / out=work.dm_sex (drop=percent);
   tables trt01p * agegr1  / out=work.dm_age (drop=percent);
run;

proc means data=adam.adsl noprint nway;
   where saffl = "Y";
   class trt01p;
   var age;
   output out=work.dm_agestat (drop=_type_ _freq_)
          n=n mean=mean std=std median=median min=min max=max;
run;

data work.dm_table;
   set work.dm_sex (in=insex)
       work.dm_age (in=inage)
       work.dm_agestat (in=instat);

   length category $ 40 value $ 20;
   if insex then do;
      category = "Sex: " || put(sex, $sexf.);
      value    = strip(put(count, 8.));
   end;
   else if inage then do;
      category = "Age group: " || strip(agegr1);
      value    = strip(put(count, 8.));
   end;
   else do;
      category = "Age, mean (SD)";
      value    = catx(" ", strip(put(mean, 8.1)), cats("(", put(std, 8.2), ")"));
   end;
run;

%export_rtf(ds=work.dm_table, file=t_demographics, title2=Demographics and Baseline Characteristics);
