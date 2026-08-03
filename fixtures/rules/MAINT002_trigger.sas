/* MAINT002 — six levels deep; the reader has lost the thread by level four. */
data work.deep;
   set sdtm.vs;
   do i = 1 to 3;
      do j = 1 to 3;
         do k = 1 to 3;
            do m = 1 to 3;
               do n = 1 to 3;
                  do p = 1 to 3;
                     total = total + 1;
                  end;
               end;
            end;
         end;
      end;
   end;
run;
